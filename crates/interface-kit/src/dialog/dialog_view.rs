use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, InputContentType, KeyEvent, PLAIN_TEXT_FORMAT, PointerEvent,
    RequestId, ServiceRequest, ServiceResult, TextCommand, TextInputDocument, TextInputRequest,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::{Dialog, DialogContent, DialogPart, DialogResponse};
use crate::animation::current_event_time;
use crate::calendar::CalendarDay;
use crate::describing::ControlDescriptions;
use crate::text_field::{FieldClipboard, FieldHost};
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf, with_kit_fonts};

/// What a dialog view asks: its content, and when it opened, which its fading in starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogShown {
    /// Its title, message, body and buttons.
    pub content: DialogContent,
    /// When it opened.
    pub time: HostTime,
}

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
    shown: Derived<DialogShown>,
    check: Option<NameCheck>,
    opened: RefCell<Option<(DialogShown, Dialog)>>,
    host: Cell<Option<DialogHost>>,
    drawn_changes: Reactive<u64>,
    paste_request: Cell<Option<RequestId>>,
    events: DialogEvents<A>,
}

/// A dialog: a kit view over the whole app area that asks one thing in a panel centred over a scrim, with a title, a
/// message, a text field, a calendar or nothing, and buttons (`docs/design/components.md`, "The dialog").
///
/// It is meant as an overlay, which [`View::overlay`] opens in its opener's scope on top of everything. It takes
/// every key and press while it is open, and its field is the kit's text field, which holds the host's text input
/// while it has the dialog's focus. It sends `events.answered` when a button is pressed, and goes once its opener's
/// value turns false.
#[must_use]
pub fn dialog<A: 'static>(shown: impl Property<DialogShown>, events: DialogEvents<A>) -> View<A> {
    dialog_view(shown, None, events)
}

/// A dialog, as [`dialog`] makes one, whose field's text `problem` checks against a property's value, such as the
/// names already taken: the problem shows once the text changed or Return was pressed, and its `Default` button is
/// disabled while there is one.
#[must_use]
pub fn dialog_checking<A: 'static, C: 'static>(
    shown: impl Property<DialogShown>,
    checked: impl Property<C>,
    problem: fn(&C, &str) -> Option<String>,
    events: DialogEvents<A>,
) -> View<A> {
    let check: NameCheck = Box::new(move |text| checked.read_with(|checked| problem(checked, text)));
    dialog_view(shown, Some(check), events)
}

fn dialog_view<A: 'static>(
    shown: impl Property<DialogShown>,
    check: Option<NameCheck>,
    events: DialogEvents<A>,
) -> View<A> {
    let mut view = leaf(
        "dialog",
        DialogLeaf {
            shown: derived_for_kit("dialog shown", move || shown.read_with(Clone::clone)),
            check,
            opened: RefCell::new(None),
            host: Cell::new(None),
            drawn_changes: Reactive::new_for_kit("dialog drawn changes", 0),
            paste_request: Cell::new(None),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

fn room_of(state: &HostState) -> Rect {
    let area = state.area;
    let covered = area.covered;
    let bottom = area
        .keyboard
        .map_or(area.size.height - covered.bottom, |keyboard| {
            keyboard.origin.y.min(area.size.height - covered.bottom)
        });
    Rect::new(
        Point::new(covered.left, covered.top),
        Size::new(
            (area.size.width - covered.left - covered.right).max(0.0),
            (bottom - covered.top).max(0.0),
        ),
    )
}

impl<A> DialogLeaf<A> {
    fn opened_dialog(&self) -> Option<(RefMut<'_, Dialog>, DialogHost)> {
        let host = self.host.get()?;
        let shown = self.shown.get();
        let mut opened = self.opened.borrow_mut();
        if opened.as_ref().is_none_or(|(was, _)| *was != shown) {
            let dialog = Dialog::show(shown.content.clone(), host.theme, shown.time);
            *opened = Some((shown, dialog));
        }
        let mut dialog = RefMut::map(opened, |opened| {
            &mut opened.as_mut().expect("the dialog was just shown").1
        });
        if let Some(check) = &self.check {
            let problem = check(dialog.text().unwrap_or_default());
            dialog.set_accepts(problem.is_none());
            let touched = dialog.is_touched();
            dialog.set_problem(problem.filter(|_| touched));
        }
        with_kit_fonts(|fonts| dialog.place(host.area, host.room, fonts));
        Some((dialog, host))
    }

    fn note_drawn_change(&self) {
        self.drawn_changes
            .set(self.drawn_changes.get_untracked_for_kit() + 1);
    }

    fn take(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let Some((mut dialog, host)) = self.opened_dialog() else {
            return EventOutcome::Ignored;
        };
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
        if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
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
            .is_none_or(|(_, dialog)| dialog.is_still(current_event_time()))
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let event = HostEvent {
            time: current_event_time(),
            kind: HostEventKind::Key(key.clone()),
        };
        self.take(&event, context)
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

    fn close(&self, time: HostTime) {
        if let Some((_, dialog)) = self.opened.borrow_mut().as_mut()
            && dialog.is_open()
        {
            dialog.close(time);
            self.note_drawn_change();
        }
    }

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::for_appearance(state.preferences.appearance)
            .for_pointer(state.abilities.primary_pointer);
        self.host.set(Some(DialogHost {
            theme,
            field: FieldHost::from_state(state),
            area: Rect::new(Point::new(0.0, 0.0), state.area.size),
            room: room_of(state),
        }));
        drop(self.opened_dialog());
        self.note_drawn_change();
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        let opened = self.opened.borrow();
        let (_, dialog) = opened.as_ref().filter(|(_, dialog)| dialog.is_open())?;
        Some(if dialog.text_contains(point) {
            HitKind::Text
        } else {
            HitKind::Control
        })
    }

    fn text_input_content_type(&self) -> Option<InputContentType> {
        self.opened
            .borrow()
            .as_ref()
            .filter(|(_, dialog)| dialog.is_open())
            .and_then(|(_, dialog)| dialog.content_type())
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
        if let Some((_, dialog)) = self
            .opened
            .borrow()
            .as_ref()
            .filter(|(_, dialog)| dialog.is_open())
        {
            dialog.describe(None, descriptions);
        }
    }
}
