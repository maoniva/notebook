use geometry::{Point, Rect, Size};
use host_contract::{
    HitKind, HostEvent, HostEventKind, HostTime, InputChanges, InputContentType, PointerEvent,
    PointerId, PointerPhase,
};
use text_layout::{Fonts, ParagraphLayout};

use crate::calendar::{Calendar, CalendarContent, CalendarDay};
use crate::text_field::{FieldClipboard, FieldHost, TextField};
use crate::{ControlId, Fade, FieldEnd, TextFieldLook, TextFieldShape, Theme};

mod describing;
mod dialog_view;
mod drawing;
mod keys;
mod placing;
mod shown_by_platform;

pub use dialog_view::{DialogAnswer, DialogEvents, dialog, dialog_checking};
pub use drawing::draw_panel_surface;

/// What a dialog holds between its message and its buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogBody {
    /// Nothing: the dialog asks a question its buttons answer.
    Nothing,
    /// A text field, which opens holding `text`, all of it selected.
    TextField {
        /// The text it opens with.
        text: String,
        /// What it shows while it holds no text.
        placeholder: String,
        /// What a person would call it.
        label: String,
    },
    /// A calendar, which takes the keys first while it has the focus, as with a finger the calendar is shown.
    Calendar(Box<CalendarContent>),
}

/// What kind of button a dialog's button is, which says how it looks and which keys press it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogButtonKind {
    /// Gives up: Escape presses it.
    Cancel,
    /// Does what the dialog asks: Return presses it.
    Default,
    /// Does what the dialog asks, which cannot be undone: Return presses it, and the focus starts on Cancel.
    Destructive,
}

/// One of a dialog's buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogButton {
    /// What the dialog answers when it is pressed.
    pub key: u32,
    /// Its word.
    pub label: String,
    /// Its kind.
    pub kind: DialogButtonKind,
}

/// What a dialog shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogContent {
    /// The id it is described with; its parts are its message, its field and its buttons.
    pub id: ControlId,
    /// Its title, which is its label.
    pub title: String,
    /// Words under the title, if any.
    pub message: Option<String>,
    /// What it holds between its message and its buttons.
    pub body: DialogBody,
    /// Its buttons, from the leading side.
    pub buttons: Vec<DialogButton>,
}

/// What a dialog did with an event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogResponse {
    /// The event was the dialog's, so nothing under it takes it. A key with text that its field does not take is not:
    /// its user leaves it to the host, which types it through the field's document, and offers it to nothing else.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The key of the button pressed. The dialog stays open until its user closes it.
    pub pressed: Option<u32>,
    /// Its field's text changed.
    pub text_changed: bool,
    /// What its field asks of the clipboard.
    pub clipboard: Option<FieldClipboard>,
    /// What its field changed itself, which the host must be told of.
    pub tell_text_input: Option<InputChanges>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DialogPart {
    Field,
    Calendar,
    Button(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct PlacedButton {
    button: DialogButton,
    words: ParagraphLayout,
    rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
struct Placed {
    area: Rect,
    panel: Rect,
    title: (ParagraphLayout, Point),
    message: Option<(ParagraphLayout, Point)>,
    problem_top: f32,
}

/// Asks one thing and waits for the answer: a title, a message, a text field or nothing, and buttons, in a panel
/// centred over a scrim that dims the rest of the app area.
///
/// While it shows it takes every key and every press. The keyboard's focus moves among its field and its buttons
/// with Tab and Shift+Tab and never leaves it; Return presses its `Default` or `Destructive` button, Escape its
/// `Cancel`. It answers the key of a button pressed and stays open until its user closes it, so that a name refused
/// can keep it open with a problem. It knows no rule about what is typed: its user says what is wrong with the text
/// and whether it can be accepted, and the `Default` button is disabled while it cannot.
#[derive(Clone, Debug, PartialEq)]
pub struct Dialog {
    id: ControlId,
    title: String,
    message: Option<String>,
    buttons: Vec<DialogButton>,
    field: Option<TextField>,
    calendar: Option<Calendar>,
    opened_with: String,
    theme: Theme,
    placed: Option<Placed>,
    placed_buttons: Vec<PlacedButton>,
    problem: Option<String>,
    problem_layout: Option<(String, ParagraphLayout)>,
    accepts: bool,
    touched: bool,
    focused: DialogPart,
    held: Option<usize>,
    fingers_left_to_platform: Vec<PointerId>,
    fade: Fade,
}

impl Dialog {
    /// Shows a dialog of `content` at `time`, fading in, with the focus on its field, or on `Cancel` in a dialog with
    /// a `Destructive` button, or on its `Default` button.
    #[must_use]
    pub fn show(content: DialogContent, theme: &Theme, time: HostTime) -> Self {
        let opened_with = match &content.body {
            DialogBody::TextField { text, .. } => text.clone(),
            DialogBody::Nothing | DialogBody::Calendar(_) => String::new(),
        };
        let calendar = match &content.body {
            DialogBody::Calendar(calendar) => Some(Calendar::new((**calendar).clone(), theme)),
            _ => None,
        };
        let field = field_of(content.body, content.id, theme);
        let focused = if calendar.is_some() {
            DialogPart::Calendar
        } else {
            first_focus(field.is_some(), &content.buttons)
        };
        let mut fade = Fade::default();
        fade.show(true, time, theme.control_fade);
        Self {
            id: content.id,
            title: content.title,
            message: content.message,
            buttons: content.buttons,
            field,
            calendar,
            opened_with,
            theme: *theme,
            placed: None,
            placed_buttons: Vec::new(),
            problem: None,
            problem_layout: None,
            accepts: true,
            touched: false,
            focused,
            held: None,
            fingers_left_to_platform: Vec::new(),
            fade,
        }
    }

    /// The text in its field, or `None` when it has none.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.field.as_ref().map(TextField::text)
    }

    /// The day its calendar has chosen, or `None` when it has none.
    #[must_use]
    pub fn chosen_day(&self) -> Option<CalendarDay> {
        self.calendar.as_ref().map(Calendar::chosen)
    }

    /// Says what is wrong with the text in its field, shown on the line under it.
    pub fn set_problem(&mut self, problem: Option<String>) {
        if let Some(field) = self.field.as_mut() {
            field.set_has_problem(problem.is_some());
        }
        self.problem = problem;
    }

    /// Says whether the text in its field can be accepted. Its `Default` button is disabled while it cannot, or
    /// while there is a problem.
    pub const fn set_accepts(&mut self, accepts: bool) {
        self.accepts = accepts;
    }

    /// Whether its text differs from what it opened with, or a person pressed Return while its `Default` button was
    /// disabled, so that its user shows a problem it held back while the dialog was as it opened.
    #[must_use]
    pub fn is_touched(&self) -> bool {
        self.touched || self.text().is_some_and(|text| text != self.opened_with)
    }

    /// Whether it is shown or fading in, rather than going.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.fade.is_shown()
    }

    /// Tells its field what the host told of it, so that the field draws no caret or selection the host draws.
    pub const fn set_host(&mut self, host: FieldHost) {
        if let Some(field) = self.field.as_mut() {
            field.set_host(host);
        }
    }

    /// Starts it going at `time`. It takes nothing while it goes.
    pub fn close(&mut self, time: HostTime) {
        self.fade.show(false, time, self.theme.control_fade);
        self.held = None;
        if let Some(field) = self.field.as_mut() {
            field.set_focused(false);
        }
    }

    /// Whether nothing of its own moves at `time`.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        self.fade.is_still(time, self.theme.control_fade)
    }

    /// What its field types, while its field has the focus.
    #[must_use]
    pub fn content_type(&self) -> Option<InputContentType> {
        if self.focused != DialogPart::Field {
            return None;
        }
        self.field.as_ref().map(|_| TextField::content_type())
    }

    /// What lies under `point` on its field, or `None` where its field does not lie.
    #[must_use]
    pub fn hit_kind_on_field(&self, point: Point) -> Option<HitKind> {
        self.field
            .as_ref()
            .filter(|_| self.is_open())?
            .hit_kind(point)
    }

    /// Whether `point` lies on its panel rather than on what it dims around it.
    #[must_use]
    pub fn panel_contains(&self, point: Point) -> bool {
        self.placed
            .as_ref()
            .is_some_and(|placed| placed.panel.contains(point))
    }

    /// Puts what the clipboard held, for a paste its field asked for, in place of its field's selection.
    pub fn paste(&mut self, text: &str) -> DialogResponse {
        let Some(field) = self.field.as_mut() else {
            return DialogResponse::default();
        };
        let response = field.paste(text);
        self.touched = true;
        DialogResponse {
            taken: true,
            redraw: true,
            text_changed: response.text_changed,
            tell_text_input: response.tell_text_input,
            ..DialogResponse::default()
        }
    }

    /// Takes every event while it is open: a press anywhere, and every key.
    pub fn handle_event(&mut self, event: &HostEvent, host: FieldHost) -> DialogResponse {
        if !self.is_open() {
            return DialogResponse::default();
        }
        let mut response = match &event.kind {
            HostEventKind::Pointer(pointer) => {
                let mut response = self.take_pointer_on_field(event, host);
                if !response.taken {
                    response = self.take_pointer_on_calendar(pointer);
                }
                if !response.taken {
                    response = self.take_pointer(pointer.phase, pointer.position);
                }
                response.taken = true;
                response
            }
            HostEventKind::Key(key) => self.take_key(event, key, host),
            HostEventKind::TextCommand(_) => self.take_on_field(event, host),
            _ => DialogResponse::default(),
        };
        if response.text_changed {
            self.touched = true;
        }
        response.redraw |= response.text_changed || response.pressed.is_some();
        response
    }

    pub(crate) fn follow_finger_left_to_platform(&mut self, pointer: &PointerEvent) -> bool {
        let left = self.fingers_left_to_platform.contains(&pointer.pointer);
        if matches!(
            pointer.phase,
            PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
        ) {
            self.fingers_left_to_platform
                .retain(|finger| *finger != pointer.pointer);
        }
        if pointer.phase == PointerPhase::Down {
            if self
                .field
                .as_ref()
                .is_some_and(|field| field.leaves_finger_to_platform(pointer))
            {
                self.fingers_left_to_platform.push(pointer.pointer);
            }
            return false;
        }
        left
    }

    fn take_pointer_on_field(&mut self, event: &HostEvent, host: FieldHost) -> DialogResponse {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return DialogResponse::default();
        };
        let on_field = self
            .field
            .as_ref()
            .is_some_and(|field| field.contains(pointer.position));
        if pointer.phase == PointerPhase::Down && on_field {
            self.set_focused(DialogPart::Field);
        }
        if self.focused != DialogPart::Field {
            return DialogResponse::default();
        }
        self.take_on_field(event, host)
    }

    fn take_pointer_on_calendar(&mut self, pointer: &PointerEvent) -> DialogResponse {
        let Some(calendar) = self.calendar.as_mut() else {
            return DialogResponse::default();
        };
        if pointer.phase == PointerPhase::Down && calendar.rect().contains(pointer.position) {
            self.focused = DialogPart::Calendar;
        }
        let response = calendar.handle_pointer(pointer);
        DialogResponse {
            taken: response.taken,
            redraw: response.redraw,
            ..DialogResponse::default()
        }
    }

    fn take_on_field(&mut self, event: &HostEvent, host: FieldHost) -> DialogResponse {
        let Some(field) = self.field.as_mut() else {
            return DialogResponse::default();
        };
        if self.focused != DialogPart::Field {
            return DialogResponse::default();
        }
        let field_response = field.handle_event(event, host);
        let mut response = DialogResponse {
            taken: field_response.taken,
            redraw: field_response.redraw,
            pressed: None,
            text_changed: field_response.text_changed,
            clipboard: field_response.clipboard,
            tell_text_input: field_response.tell_text_input,
        };
        match field_response.finished {
            Some(FieldEnd::Submitted) => response.pressed = self.press_return(),
            Some(FieldEnd::Cancelled) => response.pressed = self.cancel_key(),
            None => {}
        }
        response
    }

    fn take_pointer(&mut self, phase: PointerPhase, at: Point) -> DialogResponse {
        let on = self
            .placed_buttons
            .iter()
            .position(|placed| placed.rect.contains(at));
        match phase {
            PointerPhase::Down => {
                let held = on.filter(|&index| self.button_enabled(index));
                let redraw = held.is_some();
                self.held = held;
                DialogResponse {
                    taken: true,
                    redraw,
                    ..DialogResponse::default()
                }
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                let held = self.held.take();
                let pressed = held
                    .filter(|&index| phase == PointerPhase::Up && on == Some(index))
                    .map(|index| self.buttons[index].key);
                DialogResponse {
                    taken: true,
                    redraw: held.is_some(),
                    pressed,
                    ..DialogResponse::default()
                }
            }
            PointerPhase::Move | PointerPhase::Enter | PointerPhase::Leave => DialogResponse {
                taken: true,
                ..DialogResponse::default()
            },
        }
    }

    fn button_enabled(&self, index: usize) -> bool {
        self.buttons.get(index).is_some_and(|button| {
            button.kind != DialogButtonKind::Default || (self.accepts && self.problem.is_none())
        })
    }

    /// Lays it out, centred in `room`, with its scrim over `area`, the whole app area, and lays out its field's text.
    pub fn place(&mut self, area: Rect, room: Rect, fonts: &mut Fonts) {
        placing::place(self, area, room, fonts);
    }

    fn panel_size(&self, room: Rect) -> Size {
        let sizes = &self.theme.sizes;
        let side_room = f32::from(sizes.dialog_side_room);
        let width = f32::from(sizes.dialog_width).min(side_room.mul_add(-2.0, room.size.width));
        Size::new(width.max(0.0), 0.0)
    }
}

fn field_of(body: DialogBody, id: ControlId, theme: &Theme) -> Option<TextField> {
    let DialogBody::TextField {
        text,
        placeholder,
        label,
    } = body
    else {
        return None;
    };
    let mut field = TextField::new(
        ControlId::new(id.control, describing::FIELD_PART),
        &label,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder,
        },
        theme,
    );
    field.set_text(&text, true);
    field.set_focused(true);
    Some(field)
}

fn first_focus(has_field: bool, buttons: &[DialogButton]) -> DialogPart {
    if has_field {
        return DialogPart::Field;
    }
    let first_of = |kind| buttons.iter().position(|button| button.kind == kind);
    first_of(DialogButtonKind::Destructive)
        .and_then(|_| first_of(DialogButtonKind::Cancel))
        .or_else(|| first_of(DialogButtonKind::Default))
        .or_else(|| buttons.len().checked_sub(1))
        .map_or(DialogPart::Field, DialogPart::Button)
}
