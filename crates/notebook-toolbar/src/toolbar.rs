use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{EditMenu, PointerEvent, PointerKind};
use interface_kit::{Button, ControlLook, Picture, Row, RowItem, Theme};
use notebook_editor::{Action, action_named};
use notebook_model::{Formats, Kind};
use text_layout::{Fonts, TextStyle};

use crate::pictures;

/// One control of the toolbar: its name, what it shows and which group it sits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarControl {
    /// Its name: the name of its action in the action table, or `list` or `more` for the toolbar's own controls.
    pub name: &'static str,
    /// What it shows.
    pub face: ControlFace,
    /// The group of controls it belongs to, set apart from the next group by a divider.
    pub group: ControlGroup,
}

/// What a toolbar control shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlFace {
    /// Letters in a style, on a square control.
    Letters(&'static str, TextStyle),
    /// A word, on a control as wide as the word.
    Word(&'static str),
    /// A drawn picture, on a square control.
    Picture(Picture),
    /// Letters on one segment of the segmented control the group makes.
    Segment(&'static str),
}

/// A group of the toolbar's controls, set apart from the next group by a divider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlGroup {
    /// Cut, shown while the selection holds characters.
    Cut,
    /// Copy, shown while the selection holds characters.
    Copy,
    /// Paste, shown while the clipboard holds something to paste.
    Paste,
    /// Bold, italic, underline, strikethrough and highlight.
    Formats,
    /// The list control.
    List,
    /// Outdent and indent.
    Indents,
    /// Large heading, small heading and body, as one segmented control.
    Headings,
    /// Select all, shown while the selection holds characters and is not the whole note.
    SelectAll,
    /// Undo and redo.
    UndoAndRedo,
    /// The more control, which opens the menu.
    More,
}

const fn control(name: &'static str, face: ControlFace, group: ControlGroup) -> ToolbarControl {
    ToolbarControl { name, face, group }
}

const fn letters(name: &'static str, text: &'static str, style: TextStyle) -> ToolbarControl {
    control(name, ControlFace::Letters(text, style), ControlGroup::Formats)
}

const fn picture(name: &'static str, picture: Picture, group: ControlGroup) -> ToolbarControl {
    control(name, ControlFace::Picture(picture), group)
}

const fn segment(name: &'static str, text: &'static str) -> ToolbarControl {
    control(name, ControlFace::Segment(text), ControlGroup::Headings)
}

const BOLD: ToolbarControl = letters("bold", "B", TextStyle::BOLD);
const ITALIC: ToolbarControl = letters("italic", "I", TextStyle::ITALIC);
const UNDERLINE: ToolbarControl = letters("underline", "U", TextStyle::UNDERLINE);
const STRIKETHROUGH: ToolbarControl = letters("strikethrough", "S", TextStyle::STRIKETHROUGH);
const HIGHLIGHT: ToolbarControl = letters("highlight", "A", TextStyle::HIGHLIGHT);
const LIST: ToolbarControl = picture("list", pictures::BULLET_LIST, ControlGroup::List);
const OUTDENT: ToolbarControl = picture("outdent", pictures::OUTDENT, ControlGroup::Indents);
const INDENT: ToolbarControl = picture("indent", pictures::INDENT, ControlGroup::Indents);
const LARGE_HEADING: ToolbarControl = segment("large heading", "T1");
const SMALL_HEADING: ToolbarControl = segment("small heading", "T2");
const BODY: ToolbarControl = segment("body", "Aa");
const MORE: ToolbarControl = picture("more", pictures::MORE, ControlGroup::More);

/// The toolbar's controls with a finger, from the leading end.
pub const FINGER_CONTROLS: &[ToolbarControl] = &[
    control("cut", ControlFace::Word("Cut"), ControlGroup::Cut),
    control("copy", ControlFace::Word("Copy"), ControlGroup::Copy),
    control("paste", ControlFace::Word("Paste"), ControlGroup::Paste),
    BOLD,
    ITALIC,
    UNDERLINE,
    STRIKETHROUGH,
    HIGHLIGHT,
    LIST,
    OUTDENT,
    INDENT,
    LARGE_HEADING,
    SMALL_HEADING,
    BODY,
    control(
        "select all",
        ControlFace::Word("Select All"),
        ControlGroup::SelectAll,
    ),
    picture("undo", pictures::UNDO, ControlGroup::UndoAndRedo),
    picture("redo", pictures::REDO, ControlGroup::UndoAndRedo),
    MORE,
];

/// The toolbar's controls with a mouse or a pen, from the leading end.
pub const MOUSE_CONTROLS: &[ToolbarControl] = &[
    LIST,
    OUTDENT,
    INDENT,
    BOLD,
    ITALIC,
    UNDERLINE,
    STRIKETHROUGH,
    HIGHLIGHT,
    LARGE_HEADING,
    SMALL_HEADING,
    BODY,
    MORE,
];

/// The name of the more menu's item that opens the platform's edit menu.
pub const OPEN_EDIT_MENU: &str = "open edit menu";

/// The names of the toolbar's controls that name no action from the action table: the list control, the more
/// control and the more menu's item.
pub const OWN_CONTROL_NAMES: &[&str] = &["list", "more", OPEN_EDIT_MENU];

const MENU_GAP: f32 = 8.0;

const fn unchecked(kind: Kind) -> Kind {
    match kind {
        Kind::Checkbox { .. } => Kind::Checkbox { checked: false },
        other => other,
    }
}

/// What the toolbar's controls show and which of them are in its row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolbarState {
    /// The formats every character of the selection has.
    pub formats: Formats,
    /// The kind every block the selection touches has, or `None` when they differ. A checkbox list item counts as
    /// the kind checkbox, checked or not.
    pub kind: Option<Kind>,
    /// There is an undo step to undo.
    pub can_undo: bool,
    /// There is an undone step to redo.
    pub can_redo: bool,
    /// The selection holds characters, so Cut and Copy apply.
    pub holds_characters: bool,
    /// The selection is the whole note, so Select All would change nothing.
    pub whole_note_selected: bool,
    /// The clipboard holds something the app can paste.
    pub clipboard_holds_paste: bool,
}

/// The list kind a press of the list control gives next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NextList {
    Bullet,
    Numbered,
    Checkbox,
    None,
}

impl NextList {
    fn after(kind: Option<Kind>) -> Self {
        match kind.map(unchecked) {
            Some(Kind::Bullet) => Self::Numbered,
            Some(Kind::Numbered) => Self::Checkbox,
            Some(Kind::Checkbox { .. }) => Self::None,
            _ => Self::Bullet,
        }
    }

    const fn picture(self) -> Picture {
        match self {
            Self::Bullet => pictures::BULLET_LIST,
            Self::Numbered => pictures::NUMBERED_LIST,
            Self::Checkbox => pictures::CHECKBOX_LIST,
            Self::None => pictures::NO_LIST,
        }
    }

    const fn action(self) -> Action {
        match self {
            Self::Bullet => Action::ToggleListKind(Kind::Bullet),
            Self::Numbered => Action::ToggleListKind(Kind::Numbered),
            Self::Checkbox => Action::ToggleListKind(Kind::Checkbox { checked: false }),
            Self::None => Action::SetKind(Kind::Body),
        }
    }

    const fn described(self) -> &'static str {
        match self {
            Self::Bullet => "list next bullet",
            Self::Numbered => "list next numbered",
            Self::Checkbox => "list next checkbox",
            Self::None => "list next none",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Run(Action),
    List,
    More,
}

/// The bar of controls that floats over a notebook view: one row, which scrolls sideways inside the bar when it is
/// wider than the bar, and a menu the more control opens.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    pointer: PointerKind,
    theme: Theme,
    controls: Vec<ToolbarControl>,
    presses: Vec<Press>,
    in_row: Vec<usize>,
    state: ToolbarState,
    row: Row,
    room_width: f32,
    menu: Option<Row>,
    menu_open: bool,
    room: Rect,
}

/// What the toolbar did with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolbarResponse {
    /// The event was the toolbar's, so the notebook view under it does not take it.
    pub taken: bool,
    /// The action of the control the event activated.
    pub action: Option<Action>,
    /// The event asked for the platform's edit menu.
    pub edit_menu_asked: bool,
    /// The toolbar looks different, so it needs drawing again.
    pub redraw: bool,
}

impl Toolbar {
    /// The toolbar for an interface sized for `pointer`, its labels laid out with `fonts`, at the app area's top
    /// left corner until it is placed, scrolled to its leading end. It holds the controls of [`FINGER_CONTROLS`] or
    /// [`MOUSE_CONTROLS`], leaving out the more control when `edit_menu` is `None`, since its menu would be empty.
    ///
    /// # Panics
    ///
    /// Panics if a control names no action from the action table.
    #[must_use]
    pub fn new(fonts: &mut Fonts, theme: Theme, pointer: PointerKind, edit_menu: EditMenu) -> Self {
        let theme = theme.sized_for(pointer);
        let all = match pointer {
            PointerKind::Finger => FINGER_CONTROLS,
            PointerKind::Mouse | PointerKind::Pen => MOUSE_CONTROLS,
        };
        let controls: Vec<ToolbarControl> = all
            .iter()
            .filter(|control| control.group != ControlGroup::More || edit_menu != EditMenu::None)
            .copied()
            .collect();
        let presses = controls.iter().map(press_of).collect();
        let menu = match edit_menu {
            EditMenu::OnRequest(name) => Some(Row::new(
                vec![Button::worded(fonts, name, &theme)],
                theme,
            )),
            EditMenu::None => None,
        };
        let mut toolbar = Self {
            pointer,
            theme,
            controls,
            presses,
            in_row: Vec::new(),
            state: ToolbarState::default(),
            row: Row::of_items(Vec::new(), theme),
            room_width: f32::INFINITY,
            menu,
            menu_open: false,
            room: Rect::new(Point::new(0.0, 0.0), Size::new(f32::INFINITY, f32::INFINITY)),
        };
        toolbar.fill_row(fonts);
        toolbar
    }

    /// Makes the bar as wide as the row's controls, at most `width`, with a mouse or a pen, and `width` wide with a
    /// finger.
    pub fn arrange_within(&mut self, width: f32) {
        self.room_width = width;
        self.fit_width();
    }

    /// The bar's width and height.
    #[must_use]
    pub fn size(&self) -> Size {
        self.row.size()
    }

    /// Puts the bar's top left corner at `top_left`, and its menu by the more control inside `room`: below the bar
    /// when it fits there, and above it otherwise.
    pub fn place_at(&mut self, top_left: Point, room: Rect) {
        self.row.place_at(top_left);
        self.room = room;
        self.place_menu();
    }

    /// Closes the menu and scrolls the row back to its leading end, as the toolbar hides.
    pub fn hide(&mut self) {
        self.menu_open = false;
        self.row.scroll_to_leading_end();
    }

    /// Gives the toolbar another theme, such as on a change of appearance, sized for its pointer.
    pub fn set_theme(&mut self, theme: Theme) {
        let theme = theme.sized_for(self.pointer);
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        self.row.set_theme(theme);
        if let Some(menu) = self.menu.as_mut() {
            menu.set_theme(theme);
        }
        self.fit_width();
    }

    /// Where the bar is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        self.row.rect()
    }

    /// Whether `point` is over the bar or the open menu.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.row.contains(point) || self.open_menu().is_some_and(|menu| menu.contains(point))
    }

    /// Each control whose middle is inside the bar, by its name, with where it is, from the leading end, then the
    /// open menu's item.
    #[must_use]
    pub fn control_rects(&self) -> Vec<(&'static str, Rect)> {
        let bar = self.row.rect();
        let mut rects: Vec<(&'static str, Rect)> = self
            .in_row
            .iter()
            .enumerate()
            .filter_map(|(index, &control)| {
                let rect = self.row.control_rect(index)?;
                let middle = rect.origin.x + rect.size.width / 2.0;
                (bar.origin.x..bar.origin.x + bar.size.width)
                    .contains(&middle)
                    .then_some((self.controls[control].name, rect))
            })
            .collect();
        if let Some(rect) = self.open_menu().and_then(|menu| menu.control_rect(0)) {
            rects.push((OPEN_EDIT_MENU, rect));
        }
        rects
    }

    /// Each control in the row, scrolled into the bar or not, by its name, with how it looks now, from the leading
    /// end. The list control is named with the kind a press gives next, as `list next numbered`.
    #[must_use]
    pub fn control_looks(&self) -> Vec<(&'static str, ControlLook)> {
        self.in_row
            .iter()
            .enumerate()
            .filter_map(|(index, &control)| {
                let name = match self.presses[control] {
                    Press::List => NextList::after(self.state.kind).described(),
                    Press::Run(_) | Press::More => self.controls[control].name,
                };
                Some((name, self.row.control_look(index)?))
            })
            .collect()
    }

    /// Shows the state of the selection on the controls and in which of them the row holds, keeping how far the row
    /// is scrolled as far as its controls reach. Says whether that changed how the toolbar looks.
    pub fn show_state(&mut self, fonts: &mut Fonts, state: ToolbarState) -> bool {
        if state == self.state && !self.in_row.is_empty() {
            return false;
        }
        self.state = state;
        self.fill_row(fonts);
        true
    }

    /// Follows a pointer event over the toolbar and its menu, names the action of a control it activates, and opens
    /// or closes the menu.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> ToolbarResponse {
        let mut response = ToolbarResponse::default();
        if let Some(menu) = self.menu.as_mut().filter(|_| self.menu_open) {
            let menu_response = menu.handle_pointer(event);
            response.taken = menu_response.taken;
            response.redraw = menu_response.redraw;
            if menu_response.activated.is_some() {
                self.menu_open = false;
                response.edit_menu_asked = true;
                response.redraw = true;
                return response;
            }
            if menu_response.taken {
                return response;
            }
            if event.phase == host_contract::PointerPhase::Down {
                self.menu_open = false;
                response.redraw = true;
            }
        }
        let row_response = self.row.handle_pointer(event);
        response.taken |= row_response.taken;
        response.redraw |= row_response.redraw;
        let pressed = row_response
            .activated
            .and_then(|index| self.in_row.get(index))
            .map(|&control| self.presses[control]);
        match pressed {
            Some(Press::Run(action)) => response.action = Some(action),
            Some(Press::List) => response.action = Some(NextList::after(self.state.kind).action()),
            Some(Press::More) => {
                self.menu_open = !self.menu_open;
                self.place_menu();
                response.redraw = true;
            }
            None => {}
        }
        response
    }

    /// Adds the toolbar to a display list, and its menu over it when it is open.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.row.draw(display_list);
        if let Some(menu) = self.open_menu() {
            menu.draw(display_list);
        }
    }

    fn open_menu(&self) -> Option<&Row> {
        self.menu.as_ref().filter(|_| self.menu_open)
    }

    fn fill_row(&mut self, fonts: &mut Fonts) {
        let state = self.state;
        let in_row: Vec<usize> = (0..self.controls.len())
            .filter(|&index| shows_in_row(self.controls[index].group, state))
            .collect();
        let mut items = Vec::new();
        for (place, &index) in in_row.iter().enumerate() {
            let control = self.controls[index];
            if place > 0 && self.controls[in_row[place - 1]].group != control.group {
                items.push(RowItem::Divider);
            }
            items.push(RowItem::Control(self.button_for(fonts, index)));
        }
        if in_row == self.in_row {
            for (place, button) in items.into_iter().filter_map(control_of).enumerate() {
                self.row.set_button(place, button);
            }
        } else {
            self.in_row = in_row;
            self.row.set_items(items);
        }
        for (place, &index) in self.in_row.iter().enumerate() {
            let (on, enabled) = look_for(self.presses[index], state);
            self.row.set_on(place, on);
            self.row.set_enabled(place, enabled);
        }
        self.fit_width();
    }

    fn button_for(&self, fonts: &mut Fonts, index: usize) -> Button {
        let theme = &self.theme;
        match (self.presses[index], self.controls[index].face) {
            (Press::List, _) => Button::pictured(NextList::after(self.state.kind).picture()),
            (_, ControlFace::Letters(text, style)) => Button::labelled(fonts, text, style, theme),
            (_, ControlFace::Word(word)) => Button::worded(fonts, word, theme),
            (_, ControlFace::Picture(picture)) => Button::pictured(picture),
            (_, ControlFace::Segment(text)) => Button::segment(fonts, text, theme),
        }
    }

    fn fit_width(&mut self) {
        let width = match self.pointer {
            PointerKind::Finger => Some(self.room_width),
            PointerKind::Mouse | PointerKind::Pen => {
                (self.row.content_width() > self.room_width).then_some(self.room_width)
            }
        };
        self.row.set_width(width.filter(|width| width.is_finite()));
    }

    fn place_menu(&mut self) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let bar = self.row.rect();
        let more = self
            .in_row
            .iter()
            .position(|&control| self.presses[control] == Press::More)
            .and_then(|index| self.row.control_rect(index))
            .unwrap_or(bar);
        let size = menu.size();
        let right = (more.origin.x + more.size.width).min(bar.origin.x + bar.size.width);
        let left = (right - size.width).max(self.room.origin.x).floor();
        let below = bar.origin.y + bar.size.height + MENU_GAP;
        let top = if below + size.height <= self.room.origin.y + self.room.size.height {
            below
        } else {
            bar.origin.y - MENU_GAP - size.height
        };
        menu.place_at(Point::new(left, top.floor()));
    }
}

fn press_of(control: &ToolbarControl) -> Press {
    match control.name {
        "list" => Press::List,
        "more" => Press::More,
        name => Press::Run(
            action_named(name)
                .unwrap_or_else(|| {
                    panic!("the toolbar control {name:?} names no action from the table")
                })
                .action,
        ),
    }
}

const fn shows_in_row(group: ControlGroup, state: ToolbarState) -> bool {
    match group {
        ControlGroup::Cut | ControlGroup::Copy => state.holds_characters,
        ControlGroup::Paste => state.clipboard_holds_paste,
        ControlGroup::SelectAll => state.holds_characters && !state.whole_note_selected,
        ControlGroup::Formats
        | ControlGroup::List
        | ControlGroup::Indents
        | ControlGroup::Headings
        | ControlGroup::UndoAndRedo
        | ControlGroup::More => true,
    }
}

fn look_for(press: Press, state: ToolbarState) -> (bool, bool) {
    match press {
        Press::Run(Action::ToggleFormat(format)) => (state.formats.contains(format), true),
        Press::Run(Action::SetKind(kind)) => {
            (state.kind.map(unchecked) == Some(unchecked(kind)), true)
        }
        Press::Run(Action::Undo) => (false, state.can_undo),
        Press::Run(Action::Redo) => (false, state.can_redo),
        Press::Run(_) | Press::List | Press::More => (false, true),
    }
}

fn control_of(item: RowItem) -> Option<Button> {
    match item {
        RowItem::Control(button) => Some(button),
        RowItem::Divider => None,
    }
}
