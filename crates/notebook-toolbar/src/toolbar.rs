use drawing::Colour;
use geometry::{Point, Rect, Size};
use host_contract::{EditMenu, HostAbilities, PointerKind};
use interface_kit::{BarButtonContent, BarItemSized, Theme, bar_size};
use notebook_editor::NamedAction;
use notebook_model::{Formats, Kind};
use text_layout::Fonts;

use crate::bar_controls::{BarControl, ControlStanding, Press, controls_for};
use crate::controls::NextList;
use crate::toolbar_items::{ShownControl, ToolbarItem, items_showing, size_of_items};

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

/// The more control's menu, open or closed: a bar of one item, which opens the platform's edit menu.
#[derive(Clone, Debug, PartialEq)]
pub struct MoreMenu {
    /// Where its bar's top left corner is.
    pub top_left: Point,
    /// The theme it is drawn in.
    pub theme: Theme,
    /// What its item shows: the host's name for the platform's edit menu, which a host keeps for as long as it runs.
    pub item: BarButtonContent,
}

impl MoreMenu {
    /// Where its bar is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, self.size())
    }

    fn size(&self) -> Size {
        bar_size(&self.theme, &[BarItemSized::Button(&self.item)])
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToolbarCounts {
    pub leading_end_jumps: u32,
    pub fresh_showings: u32,
}

/// The bar of controls that floats over a notebook view.
///
/// It knows what the one row holds, how each control stands, where it is
/// and how wide, and a menu the more control opens. Its views ([`crate::toolbar_views`]) show it.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolbar {
    pointer: PointerKind,
    pub(crate) theme: Theme,
    controls: Vec<BarControl>,
    pub(crate) items: Vec<ToolbarItem>,
    state: ToolbarState,
    room_width: f32,
    top_left: Point,
    menu: Option<MoreMenu>,
    menu_open: bool,
    room: Rect,
    row_offset: f32,
    pub(crate) counts: ToolbarCounts,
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
        let theme = theme.for_pointer(pointer);
        let menu = match edit_menu {
            EditMenu::OnRequest(name) => Some(MoreMenu {
                top_left: Point::new(0.0, 0.0),
                theme,
                item: BarButtonContent::worded(fonts, name, &theme).as_menu_item(),
            }),
            EditMenu::None => None,
        };
        let mut toolbar = Self {
            pointer,
            theme,
            controls: controls_for(abilities),
            items: Vec::new(),
            state: ToolbarState::default(),
            room_width: f32::INFINITY,
            top_left: Point::new(0.0, 0.0),
            menu,
            menu_open: false,
            room: Rect::new(
                Point::new(0.0, 0.0),
                Size::new(f32::INFINITY, f32::INFINITY),
            ),
            row_offset: 0.0,
            counts: ToolbarCounts::default(),
        };
        toolbar.fill_row(fonts);
        toolbar
    }

    /// Makes the bar as wide as the row's controls, at most `width`, with a mouse or a pen, and `width` wide with a
    /// finger.
    pub const fn arrange_within(&mut self, width: f32) {
        self.room_width = width;
    }

    /// The bar's width and height.
    #[must_use]
    pub fn size(&self) -> Size {
        let of_items = size_of_items(&self.theme, &self.items);
        let width = match self.pointer {
            PointerKind::Finger if self.room_width.is_finite() => self.room_width,
            PointerKind::Finger | PointerKind::Mouse | PointerKind::Pen => {
                of_items.width.min(self.room_width)
            }
        };
        Size::new(width, of_items.height)
    }

    /// Puts the bar's top left corner at `top_left`, its row scrolled `row_offset` along from its leading end, and its
    /// menu by the more control inside `room`: below the bar when it fits there, and above it otherwise.
    pub fn place_at(&mut self, top_left: Point, room: Rect, row_offset: f32) {
        self.top_left = top_left;
        self.room = room;
        self.row_offset = row_offset;
        self.place_menu();
    }

    /// Gives the toolbar another theme, such as on a change of appearance, for its pointer.
    pub fn set_theme(&mut self, theme: Theme) {
        let theme = theme.for_pointer(self.pointer);
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        if let Some(menu) = self.menu.as_mut() {
            menu.theme = theme;
        }
    }

    /// Where the bar is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, self.size())
    }

    /// Whether `point` is over the bar or the open menu.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.rect().contains(point)
            || self
                .open_menu()
                .is_some_and(|menu| menu.rect().contains(point))
    }

    /// The name of each control in the row, from the leading end, which is the name of its view.
    #[must_use]
    pub fn control_names(&self) -> Vec<&'static str> {
        self.controls_shown()
            .map(|shown| shown.control.listed.name)
            .collect()
    }

    /// Each control in the row, scrolled into the bar or not, by its name, with how it stands now, from the leading
    /// end. The list control is named with the kind a press gives next, as `list next numbered`.
    #[must_use]
    pub fn control_standings(&self) -> Vec<(&'static str, ControlStanding)> {
        self.controls_shown()
            .map(|shown| {
                let name = match shown.control.press {
                    Press::List => NextList::after(self.state.kind).described(),
                    Press::Run(_) | Press::More | Press::PlatformPaste => shown.control.listed.name,
                };
                (name, shown.standing)
            })
            .collect()
    }

    /// The ink and the fill of the platform's paste control over the Paste control, with the toolbar over `paper`: the
    /// toolbar's ink on the bar's fill as it shows over the paper, which the bar's shadow leaves clear, opaque, since
    /// the platform draws a see-through fill as black.
    #[must_use]
    pub fn paste_control_colours(&self, paper: Colour) -> (Colour, Colour) {
        (self.theme.ink, self.theme.row_fill.over(paper))
    }

    /// Shows the state of the selection on the controls and in which of them the row holds.
    pub fn show_state(&mut self, fonts: &mut Fonts, state: ToolbarState) {
        if state != self.state {
            self.state = state;
            self.fill_row(fonts);
        }
    }

    /// Follows a press of the control named `name` in the table of controls, and gives the action it runs: the more
    /// control opens its menu or closes it, and the platform's Paste control scrolls the row back to its leading end,
    /// where the control the platform draws lies wholly in the bar.
    pub fn press(&mut self, name: &str) -> Option<NamedAction> {
        let control = self
            .controls
            .iter()
            .find(|control| control.listed.name == name)?;
        match control.press {
            Press::Run(action) => Some(action),
            Press::List => Some(NextList::after(self.state.kind).action()),
            Press::PlatformPaste => {
                let jumps = &mut self.counts.leading_end_jumps;
                *jumps = jumps.wrapping_add(1);
                None
            }
            Press::More => {
                self.menu_open = !self.menu_open;
                self.place_menu();
                None
            }
        }
    }

    /// Shows afresh, as when it is shown again before its views saw it gone: its headings' raised fill is at the chosen
    /// heading at once. Its row stays scrolled as it was.
    pub const fn show_afresh(&mut self) {
        self.counts.fresh_showings = self.counts.fresh_showings.wrapping_add(1);
    }

    /// Closes the more control's menu, and says whether it was open.
    pub const fn close_menu(&mut self) -> bool {
        std::mem::replace(&mut self.menu_open, false)
    }

    /// The more control's menu while it is open.
    #[must_use]
    pub fn open_menu(&self) -> Option<&MoreMenu> {
        self.menu.as_ref().filter(|_| self.menu_open)
    }

    fn controls_shown(&self) -> impl Iterator<Item = &ShownControl> {
        self.items.iter().flat_map(ToolbarItem::controls)
    }

    fn fill_row(&mut self, fonts: &mut Fonts) {
        self.items = items_showing(fonts, &self.theme, &self.controls, self.state);
    }

    fn place_menu(&mut self) {
        let bar = self.rect();
        let trailing_end = self.row_trailing_end();
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let size = menu.size();
        let right = trailing_end.min(bar.origin.x + bar.size.width);
        let left = (right - size.width).max(self.room.origin.x).floor();
        let gap = f32::from(self.theme.sizes.bar_gap);
        let below = bar.origin.y + bar.size.height + gap;
        let top = if below + size.height <= self.room.origin.y + self.room.size.height {
            below
        } else {
            bar.origin.y - gap - size.height
        };
        menu.top_left = Point::new(left, top.floor());
    }

    fn row_trailing_end(&self) -> f32 {
        let side_room = f32::from(self.theme.sizes.row_side_padding);
        self.top_left.x + size_of_items(&self.theme, &self.items).width
            - side_room
            - self.row_offset
    }
}
