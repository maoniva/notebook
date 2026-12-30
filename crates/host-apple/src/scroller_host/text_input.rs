use geometry::Point;
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostTime, InputChanges, InputOffset,
    KeyEvent, ScrollAxis, Scroller, ScrollerName, SheetArea, TextCommand, TextInputRequest,
};

use super::{ScrollerChange, ScrollerHost};
use crate::Utf16Document;

mod undo_and_redo;

#[derive(Debug, Default)]
pub(super) struct TextInputFollowing {
    requests: Vec<TextInputRequest>,
    from_platform: bool,
    scroller: Option<ScrollerName>,
    started_in_sheet: bool,
    kept_scroller_name_in_sheet: Option<ScrollerName>,
}

impl TextInputFollowing {
    pub(super) const fn started_in_sheet(&self) -> bool {
        self.started_in_sheet
    }
}

impl<A: App> ScrollerHost<A> {
    /// Whether the app asked something of text input that the platform has not yet been told.
    pub const fn wants_text_input_followed(&self) -> bool {
        !self.text_input.requests.is_empty()
    }

    /// What the app asked of text input since the last call, in order, with changes in a row merged into one. The
    /// caller asks once the app has drawn the frame it wanted, so that text input just started has its place.
    pub fn take_text_input_requests(&mut self) -> Vec<TextInputRequest> {
        let requests = std::mem::take(&mut self.text_input.requests);
        let started =
            |request: &TextInputRequest| matches!(request, TextInputRequest::Start { .. });
        if requests.iter().any(started) {
            self.text_input.started_in_sheet = self.state.sheet.is_some()
                && self.app.text_input().is_some_and(|document| {
                    SheetArea::is_place_of(document.caret_rect(InputOffset(0)).origin)
                });
            self.text_input.kept_scroller_name_in_sheet = None;
            if self.text_input_lies_in_sheet() {
                self.keep_scroller_of_text_input_in_sheet();
            }
        }
        requests
    }

    /// Whether the text the app takes input for lay in the sheet area as the last requests were taken, and the sheet
    /// still shows.
    pub const fn text_input_lies_in_sheet(&self) -> bool {
        self.text_input.started_in_sheet && self.state.sheet.is_some()
    }

    /// The scroller in the platform sheet that scrolls the text up and down that the app takes input for there: the
    /// innermost whose region held the middle of the caret when text input started. It stays that one wherever it
    /// scrolls the caret. Where none held the caret then, or the one kept has gone, it is the innermost that holds the
    /// caret when next asked, kept from then on. It is `None` for text that lies in none, such as a field in a header
    /// of the sheet that stays in place, and once nothing takes text.
    pub fn scroller_of_text_input_in_sheet(&mut self) -> Option<Scroller> {
        self.app.text_input()?;
        if !self.text_input_lies_in_sheet() {
            return None;
        }
        self.keep_scroller_of_text_input_in_sheet();
        self.kept_scroller_in_sheet()
    }

    fn keep_scroller_of_text_input_in_sheet(&mut self) {
        if self.kept_scroller_in_sheet().is_some() {
            return;
        }
        let caret =
            (self.app.text_input()).map(|document| document.caret_rect(document.selection().head));
        self.text_input.kept_scroller_name_in_sheet = caret.and_then(|caret| {
            let middle = Point::new(
                caret.origin.x + caret.size.width / 2.0,
                caret.origin.y + caret.size.height / 2.0,
            );
            (self.scrollers_up_and_down_in_sheet().into_iter())
                .rfind(|scroller| scroller.region.contains(middle))
                .map(|scroller| scroller.name)
        });
    }

    fn kept_scroller_in_sheet(&self) -> Option<Scroller> {
        let kept = self.text_input.kept_scroller_name_in_sheet?;
        (self.scrollers_up_and_down_in_sheet().into_iter()).find(|scroller| scroller.name == kept)
    }

    fn scrollers_up_and_down_in_sheet(&self) -> Vec<Scroller> {
        let mut scrollers = self.scrollers();
        scrollers.retain(|scroller| {
            scroller.lies_in_sheet_area() && scroller.axis == ScrollAxis::Vertical
        });
        scrollers
    }

    /// Lets the platform read and change the app's text input document, counted in UTF-16 code units, at `now`: a
    /// change it makes is timed then, since the platform's call carries no time of its own. It returns `None` when
    /// nothing that takes text has the focus.
    pub fn with_text_input_at<R>(
        &mut self,
        now: HostTime,
        call: impl FnOnce(&mut Utf16Document<'_>) -> R,
    ) -> Option<R> {
        let answer = self
            .app
            .text_input_at(now)
            .map(|document| call(&mut Utf16Document::new(document)));
        self.text_input.from_platform = true;
        self.take_app_requests();
        self.text_input.from_platform = false;
        self.pass_thread_wakes(now);
        answer
    }

    /// Sends the app a command the platform's typing made, such as UIKit's `deleteBackward`: the platform expects
    /// the change and reads the document again itself, so a change the app reports while it handles the command is
    /// not handed back.
    pub fn send_typed_command(&mut self, command: TextCommand, now: HostTime) -> EventOutcome {
        self.text_input.from_platform = true;
        let outcome = self.app.handle_event(HostEvent {
            time: now,
            kind: HostEventKind::TextCommand(command),
        });
        self.take_app_requests();
        self.text_input.from_platform = false;
        self.pass_thread_wakes(now);
        outcome
    }

    /// Sends the app a command from the platform's menus or shortcuts, such as `selectAll:`.
    pub fn send_text_command(&mut self, command: TextCommand, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::TextCommand(command))
    }

    /// Tells the app the person pressed the platform's own paste control.
    pub fn send_platform_paste_control_press(&mut self, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::PlatformPasteControlPressed)
    }

    /// Tells the app a finger began dragging the selection by a gesture of the platform's (`started`), or that it
    /// lifted or the platform took it away.
    pub fn send_platform_selection_drag(&mut self, started: bool, now: HostTime) -> EventOutcome {
        let kind = if started {
            HostEventKind::PlatformSelectionDragStarted
        } else {
            HostEventKind::PlatformSelectionDragEnded
        };
        self.deliver(now, kind)
    }

    /// Tells the app the keyboard began floating the caret (`started`), as the person holds its space bar and drags, or
    /// that the finger lifted.
    pub fn send_keyboard_caret_float(&mut self, started: bool, now: HostTime) -> EventOutcome {
        let kind = if started {
            HostEventKind::KeyboardCaretFloatStarted
        } else {
            HostEventKind::KeyboardCaretFloatEnded
        };
        self.deliver(now, kind)
    }

    /// Tells the app the platform ended the text input it started, as when the person dismisses the on-screen keyboard.
    pub fn send_text_input_ended(&mut self, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::TextInputEnded)
    }

    /// Tells the app the platform would show its own edit menu now, after a short tap that left the selection as it
    /// was when `after_tap_in_place`.
    pub fn send_edit_menu_wanted(
        &mut self,
        after_tap_in_place: bool,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(now, HostEventKind::EditMenuWanted { after_tap_in_place })
    }

    /// Sends the app a key going down or up.
    pub fn send_key(&mut self, key: KeyEvent, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::Key(key))
    }

    /// What lies under a point of the app area, as the app last drew it.
    pub fn hit_kind(&self, point: Point) -> HitKind {
        self.app.hit_kind(point)
    }

    /// Whether a finger that goes down on the platform's view at `point` is that view's, and not one of the app's own
    /// views' over it.
    pub fn leaves_finger_to_platform_view(&self, point: Point) -> bool {
        self.app.leaves_finger_to_platform_view(point)
    }

    /// Whether something over the text takes a key that types before the text does.
    pub fn takes_keys_before_text_input(&self) -> bool {
        self.app.takes_keys_before_text_input()
    }

    /// Whether only paper lies under `point`, so that a press there may move the window.
    pub fn is_bare_paper(&self, point: Point) -> bool {
        self.app.is_bare_paper(point)
    }

    /// The scroller the text input scrolls with, as the app last said when it started text input, or `None` for text
    /// that does not scroll, such as a field of the kit's.
    pub const fn text_input_scroller(&self) -> Option<ScrollerName> {
        self.text_input.scroller
    }

    /// How far from its start the app has the scroll view of the scroller `name`: the move the app asked for when
    /// one is not yet handed over, and otherwise the place last reported or handed over, or 0 when no such scroller
    /// lives. A point of the app area over that scroller lies this far along its content.
    pub fn app_scroller_offset(&self, name: ScrollerName) -> f64 {
        let pending = self
            .scroller_changes
            .iter()
            .find_map(|change| match change {
                ScrollerChange::Set {
                    scroller,
                    offset_moved: true,
                } if scroller.name == name => Some(scroller.scroller_offset),
                _ => None,
            });
        pending.unwrap_or_else(|| {
            self.scrollers
                .iter()
                .find(|known| known.name == name)
                .map_or(0.0, |known| known.scroller_offset)
        })
    }

    pub(super) fn keep_text_input_request(&mut self, request: TextInputRequest) {
        if let TextInputRequest::Start { scroller, .. } = request {
            self.text_input.scroller = scroller;
        }
        match (request, self.text_input.requests.last_mut()) {
            (TextInputRequest::Changed(_), _) if self.text_input.from_platform => {}
            (TextInputRequest::Changed(changes), Some(TextInputRequest::Changed(kept))) => {
                *kept = merged(*kept, changes);
            }
            _ => self.text_input.requests.push(request),
        }
    }
}

const fn merged(first: InputChanges, second: InputChanges) -> InputChanges {
    InputChanges {
        text: first.text || second.text,
        selection: first.selection || second.selection,
        geometry: first.geometry || second.geometry,
    }
}
