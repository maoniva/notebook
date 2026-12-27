use geometry::Point;
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostTime, InputChanges, KeyEvent,
    PointerEvent, ScrollerName, TextCommand, TextInputRequest,
};

use super::{ScrollerChange, ScrollerHost};

mod undo_and_redo;

#[derive(Debug, Default)]
pub(super) struct TextInputFollowing {
    requests: Vec<TextInputRequest>,
    from_platform: bool,
    scroller: Option<ScrollerName>,
}
use crate::Utf16Document;

impl<A: App> ScrollerHost<A> {
    /// Whether the app asked something of text input that the platform has not yet been told.
    pub const fn wants_text_input_followed(&self) -> bool {
        !self.text_input.requests.is_empty()
    }

    /// What the app asked of text input since the last call, in order, with changes in a row merged into one.
    pub fn take_text_input_requests(&mut self) -> Vec<TextInputRequest> {
        std::mem::take(&mut self.text_input.requests)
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

    /// Sends the app what a finger, a mouse or a pen did.
    pub fn send_pointer(&mut self, pointer: PointerEvent, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::Pointer(pointer))
    }

    /// What lies under a point of the app area, as the app last drew it.
    pub fn hit_kind(&self, point: Point) -> HitKind {
        self.app.hit_kind(point)
    }

    /// Whether something over the text takes a key that types before the text does.
    pub fn takes_keys_before_text_input(&self) -> bool {
        self.app.takes_keys_before_text_input()
    }

    /// Whether only paper lies under `point`, so that a press there may move the window.
    pub fn is_bare_paper(&self, point: Point) -> bool {
        self.app.is_bare_paper(point)
    }

    /// How far from its start the app has the scroll view of the scroller the text input scrolls with, as
    /// [`Self::app_scroller_offset`] says, or 0 for text input that scrolls with none.
    pub fn text_input_scroller_offset(&self) -> f64 {
        self.text_input
            .scroller
            .map_or(0.0, |name| self.app_scroller_offset(name))
    }

    /// The scroller the text input scrolls with, as the app last said when it started text input.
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
