use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    ClippedPlace, EditMenu, HostAbilities, HostTime, PasteControl, PlatformPasteControl,
    PointerEvent, PointerKind, ScrollAxis, ScrollBar,
};
use interface_kit::{Button, ControlLook, Row, RowItem, ScrollView, Theme};
use notebook_editor::{NamedAction, action_named};
use notebook_model::{Formats, Kind};
use text_layout::Fonts;

use crate::TOOLBAR_ROW_SCROLLER;
use crate::controls::{
    ControlFace, ControlGroup, FINGER_CONTROLS, MOUSE_CONTROLS, NextList, OPEN_EDIT_MENU,
    ToolbarControl,
};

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
    /// What the selection holds, which says whether Cut, Copy and Select All apply.
    pub selection: SelectionHolds,
    /// The clipboard holds something the app can paste.
    pub clipboard_holds_paste: bool,
}

/// What a selection holds, as the toolbar's clipboard words and Select All see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionHolds {
    /// No characters: the selection is a caret.
    #[default]
    Caret,
    /// Characters, but not the whole note.
    Characters,
    /// The whole note it is in.
    WholeNote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Run(NamedAction),
    List,
    More,
    PlatformPaste,
}

/// The bar of controls that floats over a notebook view: one row, which scrolls sideways inside the bar in a scroll
/// view when it is wider than the bar, and a menu the more control opens.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    pointer: PointerKind,
    pub(crate) theme: Theme,
    controls: Vec<ToolbarControl>,
    presses: Vec<Press>,
    in_row: Vec<usize>,
    state: ToolbarState,
    pub(crate) row: Row,
    pub(crate) row_scroll: ScrollView,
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
    pub action: Option<NamedAction>,
    /// The event asked for the platform's edit menu.
    pub edit_menu_asked: bool,
    /// The toolbar looks different, so it needs drawing again.
    pub redraw: bool,
}

impl Toolbar {
    /// The toolbar for a host with `abilities`, sized for its primary pointer, its labels laid out with `fonts`, at
    /// the app area's top left corner until it is placed, scrolled to its leading end. It holds the controls of
    /// [`FINGER_CONTROLS`] or [`MOUSE_CONTROLS`], leaving out the more control when the host has no edit menu, since
    /// its menu would be empty, and leaving the Paste control's word to the platform when its paste control is the
    /// platform's.
    ///
    /// # Panics
    ///
    /// Panics if a control names no action from the action table.
    #[must_use]
    pub fn new(fonts: &mut Fonts, theme: Theme, abilities: HostAbilities) -> Self {
        let pointer = abilities.primary_pointer;
        let edit_menu = abilities.edit_menu;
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
        let presses = controls
            .iter()
            .map(|control| press_of(control, abilities.paste_control))
            .collect();
        let menu = match edit_menu {
            EditMenu::OnRequest(name) => {
                Some(Row::new(vec![Button::worded(fonts, name, &theme)], theme))
            }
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
            row_scroll: ScrollView::new(
                TOOLBAR_ROW_SCROLLER,
                ScrollAxis::Horizontal,
                ScrollBar::Hidden,
            ),
            room_width: f32::INFINITY,
            menu,
            menu_open: false,
            room: Rect::new(
                Point::new(0.0, 0.0),
                Size::new(f32::INFINITY, f32::INFINITY),
            ),
        };
        toolbar.row_scroll.set_scrolling(abilities.scrolling);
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

    /// Puts the bar's top left corner at `top_left`, with the row's scroll view over it, and its menu by the more
    /// control inside `room`: below the bar when it fits there, and above it otherwise.
    pub fn place_at(&mut self, top_left: Point, room: Rect) {
        self.row.place_at(top_left);
        self.room = room;
        self.place_row_scroll();
        self.place_menu();
    }

    /// Closes the menu, scrolls the row back to its leading end and stops its scrolling, as the toolbar hides.
    pub fn hide(&mut self) {
        self.menu_open = false;
        self.scroll_row_to_leading_end();
        self.stop_scrolling();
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
                    Press::Run(_) | Press::More | Press::PlatformPaste => {
                        self.controls[control].name
                    }
                };
                Some((name, self.row.control_look(index)?))
            })
            .collect()
    }

    /// Where and how the platform's paste control goes over the Paste control, when the platform draws it, with the
    /// toolbar over `paper`: the control's whole place, clipped to the bar as the toolbar's own controls are, in the
    /// toolbar's ink on the bar's fill as it shows over its shadow and the paper, opaque, since the platform draws a
    /// see-through fill as black; `None` when none of it lies inside the bar. It is drawn whole and takes presses, as
    /// the toolbar does while it is shown.
    #[must_use]
    pub fn platform_paste_control(&self, paper: Colour) -> Option<PlatformPasteControl> {
        let index = self
            .in_row
            .iter()
            .position(|&control| self.presses[control] == Press::PlatformPaste)?;
        let rect = self.row.control_rect(index)?;
        let bar = self.row.rect();
        bar.overlap(rect)?;
        Some(PlatformPasteControl {
            place: ClippedPlace {
                rect,
                clip: bar,
                clip_corner_radius: bar.size.height / 2.0,
            },
            ink: self.theme.ink,
            fill: self.theme.row_fill.over(self.theme.row_shadow.over(paper)),
            opacity: u8::MAX,
            takes_presses: true,
        })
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

    /// Follows a pointer event at `time` over the toolbar and its menu, names the action of a control it activates,
    /// and opens or closes the menu. A finger's drag along the row that its scroll view takes for a scroll lets go of
    /// the control it pressed.
    pub fn handle_pointer(&mut self, event: &PointerEvent, time: HostTime) -> ToolbarResponse {
        let mut response = ToolbarResponse::default();
        if !self.menu_open && self.take_pointer_for_row_scroll(event, time) {
            response.taken = true;
            response.redraw = true;
            return response;
        }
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
            Some(Press::PlatformPaste) => {
                self.scroll_row_to_leading_end();
                response.redraw = true;
            }
            Some(Press::More) => {
                self.menu_open = !self.menu_open;
                self.place_menu();
                response.redraw = true;
            }
            None => {}
        }
        response
    }

    /// Adds the toolbar to a display list, and its menu over it when it is open, all of it as one picture laid over
    /// what is behind it at `opacity` 255ths, as part way through a fade: from 0 for not drawn to 255 for drawn whole.
    pub fn draw(&self, opacity: u8, display_list: &mut DisplayList) {
        match opacity {
            0 => {}
            u8::MAX => self.draw_whole(display_list),
            _ => {
                let mut items = DisplayList::new();
                self.draw_whole(&mut items);
                display_list.push(DisplayItem::Faded { opacity, items });
            }
        }
    }

    fn draw_whole(&self, display_list: &mut DisplayList) {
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
            (Press::PlatformPaste, ControlFace::Word(word)) => {
                Button::worded_room(fonts, word, theme)
            }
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
        let gap = f32::from(self.theme.sizes.bar_gap);
        let below = bar.origin.y + bar.size.height + gap;
        let top = if below + size.height <= self.room.origin.y + self.room.size.height {
            below
        } else {
            bar.origin.y - gap - size.height
        };
        menu.place_at(Point::new(left, top.floor()));
    }
}

fn press_of(control: &ToolbarControl, paste_control: PasteControl) -> Press {
    match control.name {
        "list" => Press::List,
        "more" => Press::More,
        "paste" if paste_control == PasteControl::Platform => Press::PlatformPaste,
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
        ControlGroup::Cut | ControlGroup::Copy => !matches!(state.selection, SelectionHolds::Caret),
        ControlGroup::Paste => state.clipboard_holds_paste,
        ControlGroup::SelectAll => matches!(state.selection, SelectionHolds::Characters),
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
        Press::Run(NamedAction::ToggleFormat(format)) => (state.formats.contains(format), true),
        Press::Run(NamedAction::SetKind(kind)) => (
            state.kind.map(Kind::unchecked) == Some(kind.unchecked()),
            true,
        ),
        Press::Run(NamedAction::Undo) => (false, state.can_undo),
        Press::Run(NamedAction::Redo) => (false, state.can_redo),
        Press::Run(_) | Press::List | Press::More | Press::PlatformPaste => (false, true),
    }
}

fn control_of(item: RowItem) -> Option<Button> {
    match item {
        RowItem::Control(button) => Some(button),
        RowItem::Divider => None,
    }
}
