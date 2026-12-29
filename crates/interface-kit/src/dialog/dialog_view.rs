use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    Alerts, ClipboardContent, ClipboardRepresentation, EventOutcome, HitKind, HostEvent,
    HostEventKind, HostRequest, HostState, HostTime, InputContentType, KeyEvent, PLAIN_TEXT_FORMAT,
    PointerEvent, RequestId, ServiceRequest, ServiceResult, TextCommand, TextInputDocument,
    TextInputRequest,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::shown_by_platform::DialogShownByPlatform;
use super::{Dialog, DialogContent, DialogPart, DialogResponse};
use crate::animation::current_event_time;
use crate::calendar::CalendarDay;
use crate::describing::ControlDescriptions;
use crate::keyboard_focus::types_text;
use crate::room::uncovered_room;
use crate::text_field::{FieldClipboard, FieldHost};
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf, with_kit_fonts};

/// The answer of a dialog view: the key of the button pressed, with the text of its field and the day its calendar
/// chose, for a dialog that has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogAnswer {
    /// The key of the button pressed, by the pointer, Return or Escape.
    pub button: u32,
    /// The text in its field.
    pub text: Option<String>,
    /// The day its calendar chose.
    pub day: Option<CalendarDay>,
}

/// The plain function that makes a dialog view's action from its answer.
#[derive(Debug)]
pub struct DialogEvents<A> {
    /// The action for a button pressed. The dialog stays open until its opener's value turns false.
    pub answered: fn(DialogAnswer) -> A,
}

impl<A> Clone for DialogEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for DialogEvents<A> {}

type NameCheck = Box<dyn Fn(&str) -> Option<String>>;

#[derive(Clone, Copy)]
struct DialogHost {
    theme: Theme,
    field: FieldHost,
    area: Rect,
    room: Rect,
}

struct DialogLeaf<A> {
    content: Derived<DialogContent>,
    check: Option<NameCheck>,
    opened: RefCell<Option<Dialog>>,
    by_platform: RefCell<Option<DialogShownByPlatform>>,
    host: Cell<Option<DialogHost>>,
    drawn_changes: Reactive<u64>,
    paste_request: Cell<Option<RequestId>>,
    events: DialogEvents<A>,
}

/// A dialog: a panel centred over a scrim that asks one thing.
///
/// It lies over the whole app area, with a title, a message, a text field, a calendar or nothing, and buttons
/// (`docs/design/components.md`, "The dialog").
///
/// It is meant as an overlay, which [`View::overlay`] opens in its opener's scope on top of everything. While it is
/// open nothing under it sees a pointer, key, scroll or text command, or the platform's edit menu or paste control:
/// it takes them, but for a key that types text, which it hands back to the host for its text input. Its field is
/// the kit's text field, which holds the host's text input while it has the dialog's focus. It sends
/// `events.answered` when a button is pressed, and goes once its opener's value turns false.
///
/// On a host whose alerts are the platform's ([`Alerts::Platform`]) it draws nothing: it hands the host what it shows, and
/// sends the same answer when the host says how the alert closed. A dialog that holds a calendar, or that has no `Cancel`
/// button, is the kit's there too.
#[must_use]
pub fn dialog<A: 'static>(
    content: impl Property<DialogContent>,
    events: DialogEvents<A>,
) -> View<A> {
    dialog_view(content, None, events)
}

/// A dialog, as [`dialog`] makes one, whose field's text `problem` checks against a property's value.
///
/// The value is such as the names already taken: the problem shows once the text changed or Return was pressed, and
/// its `Default` button is disabled while there is one.
#[must_use]
pub fn dialog_checking<A: 'static, C: 'static>(
    content: impl Property<DialogContent>,
    checked: impl Property<C>,
    problem: fn(&C, &str) -> Option<String>,
    events: DialogEvents<A>,
) -> View<A> {
    let check: NameCheck =
        Box::new(move |text| checked.read_with(|checked| problem(checked, text)));
    dialog_view(content, Some(check), events)
}

fn dialog_view<A: 'static>(
    content: impl Property<DialogContent>,
    check: Option<NameCheck>,
    events: DialogEvents<A>,
) -> View<A> {
    let mut view = leaf(
        "dialog",
        DialogLeaf {
            content: derived_for_kit("dialog content", move || content.read_with(Clone::clone)),
            check,
            opened: RefCell::new(None),
            by_platform: RefCell::new(None),
            host: Cell::new(None),
            drawn_changes: Reactive::new_for_kit("dialog drawn changes", 0),
            paste_request: Cell::new(None),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

impl DialogContent {
    /// A dialog of no words and no buttons, for a dialog view's property while no dialog of its opener is open, since
    /// an overlay is set up only while it shows but its property is read once more as it closes.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            id: crate::ControlId::new("empty dialog", 0),
            title: String::new(),
            message: None,
            body: super::DialogBody::Nothing,
            buttons: Vec::new(),
        }
    }
}

impl<A> DialogLeaf<A> {
    fn hands_over_to_platform_on(&self, state: &HostState) -> bool {
        if state.abilities.alerts != Alerts::Platform || self.opened.borrow().is_some() {
            return false;
        }
        let mut by_platform = self.by_platform.borrow_mut();
        if by_platform.is_none() {
            *by_platform = DialogShownByPlatform::of(self.content.get());
        }
        by_platform.is_some()
    }

    fn problem_with(&self, text: &str) -> Option<String> {
        self.check.as_ref().and_then(|check| check(text))
    }

    fn platform_alert_is_open(&self) -> Option<bool> {
        (self.by_platform.borrow().as_ref()).map(DialogShownByPlatform::is_open)
    }

    fn opened_dialog(&self) -> Option<(RefMut<'_, Dialog>, DialogHost)> {
        let host = self.host.get()?;
        let mut opened = self.opened.borrow_mut();
        if opened.is_none() {
            let dialog = Dialog::show(self.content.get(), &host.theme, current_event_time());
            *opened = Some(dialog);
        }
        let mut dialog = RefMut::map(opened, |opened| {
            opened.as_mut().expect("the dialog was just shown")
        });
        if let Some(check) = &self.check {
            let problem = check(dialog.text().unwrap_or_default());
            dialog.set_accepts(problem.is_none());
            let touched = dialog.is_touched();
            dialog.set_problem(problem.filter(|_| touched));
        }
        dialog.set_host(host.field);
        with_kit_fonts(|fonts| dialog.place(host.area, host.room, fonts));
        Some((dialog, host))
    }

    fn note_drawn_change(&self) {
        self.drawn_changes
            .set(self.drawn_changes.get_untracked_for_kit() + 1);
    }

    fn take(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        match self.platform_alert_is_open() {
            Some(true) => return EventOutcome::Handled,
            Some(false) => return EventOutcome::Ignored,
            None => {}
        }
        let Some((mut dialog, host)) = self.opened_dialog() else {
            return EventOutcome::Ignored;
        };
        if let HostEventKind::Pointer(pointer) = &event.kind
            && dialog.follow_finger_left_to_platform(pointer)
        {
            return EventOutcome::Ignored;
        }
        let response = dialog.handle_event(event, host.field);
        let answer = response.pressed.map(|button| DialogAnswer {
            button,
            text: dialog.text().map(str::to_owned),
            day: dialog.chosen_day(),
        });
        drop(dialog);
        self.take_response(&response, context);
        if let Some(answer) = answer {
            context.send((self.events.answered)(answer));
        }
        match &event.kind {
            HostEventKind::Key(key) if !response.taken && types_text(key) => EventOutcome::Ignored,
            _ => EventOutcome::Handled,
        }
    }

    fn take_response(&self, response: &DialogResponse, context: &mut LeafContext<'_, A>) {
        self.note_drawn_change();
        if let Some(changes) = response.tell_text_input {
            context.request(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        match &response.clipboard {
            Some(FieldClipboard::Write(text)) => {
                context.ask(ServiceRequest::WriteClipboard(ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text(text)],
                }));
            }
            Some(FieldClipboard::Read) => {
                let id = context.ask(ServiceRequest::ReadClipboard {
                    formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
                });
                self.paste_request.set(Some(id));
            }
            None => {}
        }
    }
}

impl<A: 'static> Leaf<A> for DialogLeaf<A> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        self.drawn_changes.get();
        let time = context.frame_time();
        if let Some((dialog, _)) = self.opened_dialog() {
            dialog.draw(time, display_list);
        }
    }

    fn is_still(&self) -> bool {
        self.opened
            .borrow()
            .as_ref()
            .is_none_or(|dialog| dialog.is_still(current_event_time()))
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let event = HostEvent {
            time: current_event_time(),
            kind: HostEventKind::Key(key.clone()),
        };
        self.take(&event, context)
    }

    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        match &event.kind {
            HostEventKind::AlertTextChanged { alert, text } => {
                let by_platform = self.by_platform.borrow();
                let checked = (by_platform.as_ref())
                    .and_then(|dialog| dialog.check_changed(*alert, self.problem_with(text)));
                if let Some(checked) = checked {
                    context.request(checked);
                }
                EventOutcome::Handled
            }
            HostEventKind::EditMenuWanted { .. } | HostEventKind::PlatformPasteControlPressed => {
                self.take(event, context)
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        let event = HostEvent {
            time,
            kind: HostEventKind::Pointer(*pointer),
        };
        self.take(&event, context)
    }

    fn text_command(&self, command: TextCommand, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let event = HostEvent {
            time: current_event_time(),
            kind: HostEventKind::TextCommand(command),
        };
        self.take(&event, context)
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        if let Some(dialog) = self.by_platform.borrow_mut().as_mut() {
            dialog.ask(&|text| self.problem_with(text), ask);
        }
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        if let Some(dialog) = self.by_platform.borrow_mut().as_mut() {
            dialog.close_unanswered(requests);
        }
    }

    fn close(&self, time: HostTime) {
        if let Some(dialog) = self.opened.borrow_mut().as_mut()
            && dialog.is_open()
        {
            dialog.close(time);
            self.note_drawn_change();
        }
    }

    fn follow_host(&self, state: &HostState) {
        if self.hands_over_to_platform_on(state) {
            return;
        }
        let theme = Theme::for_host(state);
        self.host.set(Some(DialogHost {
            theme,
            field: FieldHost::from_state(state),
            area: Rect::new(Point::new(0.0, 0.0), state.area.size),
            room: uncovered_room(&state.area),
        }));
        drop(self.opened_dialog());
        self.note_drawn_change();
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        if let Some(is_open) = self.platform_alert_is_open() {
            return is_open.then_some(HitKind::Control);
        }
        let opened = self.opened.borrow();
        let dialog = opened.as_ref().filter(|dialog| dialog.is_open())?;
        Some(dialog.hit_kind_on_field(point).unwrap_or(HitKind::Control))
    }

    fn is_bare_paper(&self, point: Point) -> Option<bool> {
        let opened = self.opened.borrow();
        let dialog = opened.as_ref().filter(|dialog| dialog.is_open())?;
        Some(!dialog.panel_contains(point))
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        self.opened
            .borrow()
            .as_ref()
            .filter(|dialog| dialog.is_open())
            .and_then(super::Dialog::content_type)
    }

    fn stops_text_input_under_it(&self) -> bool {
        self.platform_alert_is_open() == Some(true)
    }

    fn text_input(&self) -> Option<RefMut<'_, dyn TextInputDocument>> {
        let (dialog, _) = self.opened_dialog()?;
        RefMut::filter_map(dialog, |dialog| {
            if dialog.focused != DialogPart::Field || !dialog.is_open() {
                return None;
            }
            dialog
                .field
                .as_mut()
                .map(|field| field as &mut dyn TextInputDocument)
        })
        .ok()
    }

    fn text_input_written(&self, _: &mut LeafContext<'_, A>) {
        self.note_drawn_change();
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let answer = (self.by_platform.borrow_mut().as_mut())
            .and_then(|dialog| dialog.answer_of_reply(id, result, &|text| self.problem_with(text)));
        if let Some(answer) = answer {
            context.send((self.events.answered)(answer));
            return;
        }
        if self.paste_request.get() != Some(id) {
            return;
        }
        self.paste_request.set(None);
        let ServiceResult::ClipboardRead(read) = result else {
            return;
        };
        let Some(text) = read.plain_text() else {
            return;
        };
        let Some((mut dialog, _)) = self.opened_dialog() else {
            return;
        };
        let response = dialog.paste(text);
        drop(dialog);
        self.take_response(&response, context);
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        if let Some(dialog) = self
            .opened
            .borrow()
            .as_ref()
            .filter(|dialog| dialog.is_open())
        {
            dialog.describe(descriptions);
        }
    }
}
