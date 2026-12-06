use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::{
    Capitalize, HostEvent, HostEventKind, HostState, HostTime, InputChanges, InputContentType,
    InputOffset, InputRange, InputSelection, KeyConventions, KeyEvent, ReturnKey, TextCommand,
};
use text_layout::{Fonts, Paragraph, ParagraphLayout, StyledRange, TextStyle};

use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Picture, Role,
    Theme,
};

mod applying;
mod document;
mod drawing;
mod editing;
mod field_view;
mod pointer;

pub use field_view::{TextFieldEvents, text_field};

const CLICK_DISTANCE: f32 = 4.0;

const CLEAR_BUTTON_PART: u64 = 1;

/// The shape of a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextFieldShape {
    /// Fully rounded ends and the toolbar's look, for a field that stands alone, such as search.
    Capsule,
    /// Rounded corners on a fill of its own, for a field in a dialog.
    Rounded,
}

/// What a text field looks like beyond its text: its shape, a picture before the text, and the words it shows while
/// it holds none.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFieldLook {
    /// Its shape.
    pub shape: TextFieldShape,
    /// A picture before its text, such as a magnifying glass.
    pub leading: Option<Picture>,
    /// What it shows in the secondary ink while it holds no text.
    pub placeholder: String,
}

/// What the host tells a text field about how the person uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldHost {
    /// Which modifier key a shortcut takes.
    pub key_conventions: KeyConventions,
    /// The longest gap between two clicks that count as one double click.
    pub double_click_interval: Duration,
    /// Whether the host draws the caret, so that the field draws none.
    pub draws_caret: bool,
    /// Whether the host draws the selection, so that the field draws none.
    pub draws_selection: bool,
}

impl FieldHost {
    /// What `state` tells a text field.
    #[must_use]
    pub const fn from_state(state: &HostState) -> Self {
        Self {
            key_conventions: state.abilities.key_conventions,
            double_click_interval: state.preferences.double_click_interval,
            draws_caret: state.abilities.draws_caret,
            draws_selection: state.abilities.draws_selection,
        }
    }
}

/// How a text field's user is asked to finish with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEnd {
    /// Return: the text is left as it is.
    Submitted,
    /// Escape.
    Cancelled,
}

/// What a text field asks of the clipboard, for its user to carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldClipboard {
    /// Write this plain text, for a cut or a copy.
    Write(String),
    /// Read plain text, for a paste, which comes back through [`TextField::paste`].
    Read,
}

/// What a text field did with an event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextFieldResponse {
    /// The event was the field's, so nothing else takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// Its text changed.
    pub text_changed: bool,
    /// Return or Escape asked its user to finish with it.
    pub finished: Option<FieldEnd>,
    /// What it asks of the clipboard.
    pub clipboard: Option<FieldClipboard>,
    /// What it changed itself, not through its text input document, which the host must be told of.
    pub tell_text_input: Option<InputChanges>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectingBy {
    Character,
    Word,
    Everything,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    time: HostTime,
    point: Point,
    selecting_by: SelectingBy,
}

#[derive(Clone, Debug, PartialEq)]
struct Laid {
    text: String,
    composing: Option<InputRange>,
    layout: ParagraphLayout,
}

/// One line of text a person edits, on the same text input path as the notebook view (ADR 0007).
///
/// While it has the keyboard's focus its user gives it as the text input document, so that typing, an input
/// method's composing and the platform's selection reach it only through that document. It holds no line break: one
/// typed, composed or pasted becomes a space. Text wider than its room scrolls sideways inside it, by as little as
/// keeps the selection head in view. It lays its text out again when its user calls [`TextField::lay_out`], before
/// it is drawn or pressed, since its document is written without the fonts.
#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    id: ControlId,
    label: String,
    look: TextFieldLook,
    theme: Theme,
    rect: Rect,
    text: String,
    selection: InputSelection,
    composing: Option<InputRange>,
    focused: bool,
    has_problem: bool,
    scroll_x: f32,
    laid: Option<Laid>,
    placeholder: Option<ParagraphLayout>,
    last_press: Option<Press>,
    dragging: Option<SelectingBy>,
    clear_held: bool,
    host: Option<FieldHost>,
}

impl TextField {
    /// An empty field described as `id` and labelled `label`, which looks as `look` says, placed nowhere.
    #[must_use]
    pub fn new(id: ControlId, label: &str, look: TextFieldLook, theme: Theme) -> Self {
        Self {
            id,
            label: label.to_owned(),
            look,
            theme,
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            text: String::new(),
            selection: InputSelection::default(),
            composing: None,
            focused: false,
            has_problem: false,
            scroll_x: 0.0,
            laid: None,
            placeholder: None,
            last_press: None,
            dragging: None,
            clear_held: false,
            host: None,
        }
    }

    /// Draws and sizes it in `theme` from now on, as when the pointer or the appearance changes.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.laid = None;
            self.placeholder = None;
        }
    }

    /// Puts it at `rect`, which its height fills.
    pub const fn place(&mut self, rect: Rect) {
        self.rect = rect;
    }

    /// Where it lies.
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.rect
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> ControlId {
        self.id
    }

    /// The text it holds, composing text included.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The selection in its text, in UTF-8 bytes.
    #[must_use]
    pub const fn selection(&self) -> InputSelection {
        self.selection
    }

    /// Puts `text` in place of what it holds, with line breaks made spaces, and the caret at its end, or with all of
    /// it selected.
    pub fn set_text(&mut self, text: &str, select_all: bool) {
        self.text = one_line(text);
        self.composing = None;
        let end = InputOffset(self.text.len());
        self.selection = InputSelection {
            anchor: if select_all { InputOffset(0) } else { end },
            head: end,
        };
    }

    /// Follows what the host tells it, such as whether the host draws the caret and the selection.
    pub const fn set_host(&mut self, host: FieldHost) {
        self.host = Some(host);
    }

    /// Whether it has the keyboard's focus, so that it draws its caret.
    pub const fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Whether what it holds is wrong, so that its hairline is drawn in the destructive colour.
    pub const fn set_has_problem(&mut self, has_problem: bool) {
        self.has_problem = has_problem;
    }

    /// What it types: one line, with no autocorrect or capitals, whose on-screen Return reads "Done".
    #[must_use]
    pub const fn content_type(&self) -> InputContentType {
        InputContentType {
            multiline: false,
            autocorrect: false,
            spellcheck: false,
            capitalize: Capitalize::None,
            return_key: ReturnKey::Done,
        }
    }

    /// Lays out its text and placeholder with `fonts` when they changed since it last did, and scrolls its text
    /// sideways to keep the selection head in view. Says whether the text moved on screen.
    pub fn lay_out(&mut self, fonts: &mut Fonts) -> bool {
        let sizes = self.theme.sizes;
        if self.placeholder.is_none() {
            self.placeholder = Some(fonts.lay_out_paragraph(
                Paragraph::plain(&self.look.placeholder, sizes.text_field),
                u16::MAX,
            ));
        }
        let current = self
            .laid
            .as_ref()
            .is_some_and(|laid| laid.text == self.text && laid.composing == self.composing);
        if !current {
            let underlined: Vec<StyledRange> = self
                .composing
                .iter()
                .map(|range| StyledRange {
                    range: range.start.0..range.end.0,
                    style: TextStyle::UNDERLINE,
                })
                .collect();
            let layout = fonts.lay_out_paragraph(
                Paragraph {
                    text: &self.text,
                    styled_ranges: &underlined,
                    style: sizes.text_field,
                },
                u16::MAX,
            );
            self.laid = Some(Laid {
                text: self.text.clone(),
                composing: self.composing,
                layout,
            });
        }
        let scroll_before = self.scroll_x;
        self.keep_head_in_view();
        !current || (self.scroll_x - scroll_before).abs() > f32::EPSILON
    }

    /// Takes the pointer over it, a key while it has the keyboard's focus, and the platform's text commands.
    pub fn handle_event(&mut self, event: &HostEvent, host: FieldHost) -> TextFieldResponse {
        self.set_host(host);
        match &event.kind {
            HostEventKind::Pointer(pointer) => {
                self.take_pointer(pointer, event.time, host.double_click_interval)
            }
            HostEventKind::Key(key) if self.focused => self.take_key(key, host),
            HostEventKind::TextCommand(command) if self.focused => {
                self.take_command(*command, host)
            }
            _ => TextFieldResponse::default(),
        }
    }

    fn take_key(&mut self, key: &KeyEvent, host: FieldHost) -> TextFieldResponse {
        self.set_host(host);
        let Some(edit) = editing::edit_for_key(key, host.key_conventions) else {
            return TextFieldResponse::default();
        };
        self.apply(edit)
    }

    fn take_command(&mut self, command: TextCommand, host: FieldHost) -> TextFieldResponse {
        self.set_host(host);
        self.apply(editing::edit_for_command(command))
    }

    /// Puts `text`, what the clipboard held for a paste the field asked for, in place of the selection.
    pub fn paste(&mut self, text: &str) -> TextFieldResponse {
        let range = self.selection.range();
        self.replace(range, &one_line(text));
        changed_by_the_field(true)
    }

    /// Whether `point` lies on it.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.rect.contains(point)
    }

    /// Whether `point` lies on its text, where a host that runs the selection gestures runs them.
    #[must_use]
    pub fn text_contains(&self, point: Point) -> bool {
        self.text_room().contains(point)
    }

    /// Adds itself inside `parent` as a text field with its text as its value, `problem` as what is wrong with it,
    /// and its clear button inside it while it holds text.
    pub fn describe(
        &self,
        parent: Option<ControlId>,
        problem: Option<&str>,
        descriptions: &mut ControlDescriptions,
    ) {
        self.describe_focused(parent, problem, self.focused, descriptions);
    }

    fn describe_focused(
        &self,
        parent: Option<ControlId>,
        problem: Option<&str>,
        focused: bool,
        descriptions: &mut ControlDescriptions,
    ) {
        descriptions.push(ControlDescription {
            id: self.id,
            parent,
            role: Role::TextField,
            label: self.label.clone(),
            value: Some(self.text.clone()),
            rect: self.rect,
            states: ControlStates::NONE.with_if(ControlState::Focused, focused),
            place_in_set: None,
            problem: problem.map(str::to_owned),
        });
        if let Some(clear) = self.clear_rect() {
            descriptions.push(ControlDescription {
                id: ControlId::new(self.id.control, CLEAR_BUTTON_PART),
                parent: Some(self.id),
                role: Role::Button,
                label: "Clear".to_owned(),
                value: None,
                rect: clear,
                states: ControlStates::NONE,
                place_in_set: None,
                problem: None,
            });
        }
    }

    fn text_room(&self) -> Rect {
        let sizes = &self.theme.sizes;
        let mut left = self.rect.origin.x + f32::from(sizes.text_field_inset);
        if self.look.leading.is_some() {
            left +=
                f32::from(sizes.text_field_picture_size) + f32::from(sizes.text_field_picture_gap);
        }
        let trailing = if self.text.is_empty() {
            f32::from(sizes.text_field_inset)
        } else {
            f32::from(sizes.text_field_clear_size) + f32::from(sizes.text_field_clear_room)
        };
        let right = self.rect.origin.x + self.rect.size.width - trailing;
        Rect::new(
            Point::new(left, self.rect.origin.y),
            Size::new((right - left).max(0.0), self.rect.size.height),
        )
    }

    fn clear_rect(&self) -> Option<Rect> {
        if self.text.is_empty() {
            return None;
        }
        let sizes = &self.theme.sizes;
        let size = f32::from(sizes.text_field_clear_size);
        Some(Rect::new(
            Point::new(
                self.rect.origin.x + self.rect.size.width
                    - f32::from(sizes.text_field_clear_room)
                    - size,
                self.rect.origin.y + (self.rect.size.height - size) / 2.0,
            ),
            Size::new(size, size),
        ))
    }

    fn text_origin(&self) -> Point {
        let room = self.text_room();
        let line_height = f32::from(self.theme.sizes.text_field.line_height);
        Point::new(
            room.origin.x - self.scroll_x,
            crate::centring::centred_start(self.rect.origin.y, self.rect.size.height, line_height),
        )
    }

    fn x_at(&self, offset: InputOffset) -> f32 {
        let x = self.laid.as_ref().map_or(0.0, |laid| {
            laid.layout
                .caret_place(text_layout::CaretOffset::after(
                    offset.0.min(laid.text.len()),
                ))
                .x
        });
        self.text_origin().x + x
    }

    fn offset_at_x(&self, x: f32) -> InputOffset {
        let Some(laid) = self.laid.as_ref() else {
            return InputOffset(0);
        };
        let local = Point::new(x - self.text_origin().x, 0.0);
        InputOffset(
            laid.layout
                .text_offset_at(local)
                .text_offset
                .min(self.text.len()),
        )
    }

    fn keep_head_in_view(&mut self) {
        let room = self.text_room();
        let caret = f32::from(self.theme.sizes.text_field_caret_width);
        let text_width = self.laid.as_ref().map_or(0.0, |laid| laid.layout.width());
        let head = self.x_at(self.selection.head) + self.scroll_x - room.origin.x;
        let most = (text_width + caret - room.size.width).max(0.0);
        if head + caret > self.scroll_x + room.size.width {
            self.scroll_x = head + caret - room.size.width;
        }
        if head < self.scroll_x {
            self.scroll_x = head;
        }
        self.scroll_x = self.scroll_x.clamp(0.0, most);
    }

    fn replace(&mut self, range: InputRange, text: &str) {
        let start = range.start.0.min(self.text.len());
        let end = range.end.0.clamp(start, self.text.len());
        self.text.replace_range(start..end, text);
        let caret = InputOffset(start + text.len());
        self.selection = InputSelection {
            anchor: caret,
            head: caret,
        };
        self.composing = None;
    }
}

fn one_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

fn taken() -> TextFieldResponse {
    TextFieldResponse {
        taken: true,
        ..TextFieldResponse::default()
    }
}

fn changed_by_the_field(text_changed: bool) -> TextFieldResponse {
    TextFieldResponse {
        taken: true,
        redraw: true,
        text_changed,
        tell_text_input: Some(InputChanges {
            text: text_changed,
            selection: true,
            geometry: true,
        }),
        ..TextFieldResponse::default()
    }
}
