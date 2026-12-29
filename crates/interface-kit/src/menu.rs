use geometry::{Point, Rect};
use host_contract::{HostEvent, HostEventKind, HostTime, MenuPicture};
use text_layout::{Fonts, ParagraphLayout};

use crate::{BarAppearance, ControlId, Theme};

mod describing;
mod drawing;
mod keys;
mod menu_view;
mod placing;
mod pointer;
mod shown_by_platform;

pub use menu_view::{MenuEvents, MenuShown, menu};
pub use placing::room_inside;

/// What a menu's user tells its items apart by, such as an enum of its own choices.
pub trait MenuItemKey: Copy + Eq + std::fmt::Debug {}

impl<K: Copy + Eq + std::fmt::Debug> MenuItemKey for K {}

/// How an item of a menu shows as a button in a row, on a host whose menus have such rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuButton {
    short_label: String,
    destructive: bool,
    in_a_list: bool,
}

impl MenuButton {
    /// A button that shows `short_label` under its item's picture.
    #[must_use]
    pub fn new(short_label: &str) -> Self {
        Self {
            short_label: short_label.to_owned(),
            destructive: false,
            in_a_list: true,
        }
    }

    /// The same button, with the platform's look for what deletes. Its item in a list keeps the look it has.
    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// The same button, whose item is left out where the host shows a list in place of the row, unless `in_a_list`.
    #[must_use]
    pub const fn in_a_list(mut self, in_a_list: bool) -> Self {
        self.in_a_list = in_a_list;
        self
    }
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem<K> {
    /// An item that is chosen, answering its key.
    Item {
        /// What choosing it answers, which its user turns into an action.
        key: K,
        /// Its words, which are its label.
        label: String,
        /// A line under the label, in the secondary ink.
        second_line: Option<String>,
        /// A picture beside the label, which only a platform's menu shows.
        picture: Option<MenuPicture>,
        /// How it shows as a button, or `None` for an item that is only ever one of a list. Buttons next to each other
        /// make one row on a host whose menus have such rows; every other host lists them where they stand.
        button: Option<MenuButton>,
        /// Whether it shows a check mark.
        checked: bool,
        /// Whether it can be chosen. A disabled item is never highlighted by the mouse, and the keys still stop on
        /// it.
        enabled: bool,
        /// Whether choosing it deletes or loses something, which its label's colour says.
        destructive: bool,
    },
    /// An item that opens a submenu of items, which hold no submenu of their own.
    Submenu {
        /// Its words, which are its label.
        label: String,
        /// The submenu's items.
        items: Vec<Self>,
    },
    /// A line between two sections.
    Section,
}

impl<K: MenuItemKey> MenuItem<K> {
    /// An item labelled `label` that answers `key`, enabled, with no check mark and no second line.
    #[must_use]
    pub fn item(key: K, label: &str) -> Self {
        Self::Item {
            key,
            label: label.to_owned(),
            second_line: None,
            picture: None,
            button: None,
            checked: false,
            enabled: true,
            destructive: false,
        }
    }

    /// The same item, with a check mark when `checked`.
    #[must_use]
    pub const fn checked(mut self, checked: bool) -> Self {
        if let Self::Item { checked: held, .. } = &mut self {
            *held = checked;
        }
        self
    }

    /// The same item, disabled unless `enabled`.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        if let Self::Item { enabled: held, .. } = &mut self {
            *held = enabled;
        }
        self
    }

    /// The same item, destructive.
    #[must_use]
    pub const fn destructive(mut self) -> Self {
        if let Self::Item { destructive, .. } = &mut self {
            *destructive = true;
        }
        self
    }

    /// The same item, with `picture` beside its label.
    #[must_use]
    pub const fn with_picture(mut self, picture: MenuPicture) -> Self {
        if let Self::Item { picture: held, .. } = &mut self {
            *held = Some(picture);
        }
        self
    }

    /// The same item, shown as `button` where the host's menus have rows of buttons.
    #[must_use]
    pub fn as_button(mut self, button: MenuButton) -> Self {
        if let Self::Item { button: held, .. } = &mut self {
            *held = Some(button);
        }
        self
    }

    /// The same item, with `second_line` under its label.
    #[must_use]
    pub fn with_second_line(mut self, second_line: &str) -> Self {
        if let Self::Item {
            second_line: held, ..
        } = &mut self
        {
            *held = Some(second_line.to_owned());
        }
        self
    }

    fn label(&self) -> Option<&str> {
        match self {
            Self::Item { label, .. } | Self::Submenu { label, .. } => Some(label),
            Self::Section => None,
        }
    }

    const fn is_in_a_list(&self) -> bool {
        match self {
            Self::Item {
                button: Some(button),
                ..
            } => button.in_a_list,
            _ => true,
        }
    }

    const fn can_be_chosen(&self) -> bool {
        match self {
            Self::Item { enabled, .. } => *enabled,
            Self::Submenu { .. } => true,
            Self::Section => false,
        }
    }
}

/// What a menu holds: its id, its label, and its items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuContent<K> {
    /// The id it is described with; its items are its parts.
    pub id: ControlId,
    /// What a person would call it, such as the name of the control it opens from.
    pub label: String,
    /// Its items, top to bottom.
    pub items: Vec<MenuItem<K>>,
}

/// Where a menu opens from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuFrom {
    /// Below a control, or above it where there is no room below.
    Control(Rect),
    /// Below text the menu is about, or above it where there is no room below. The kit draws it on every host, since
    /// a platform's menu may open over what it opens from and hide the text.
    Text(Rect),
    /// At a point, as a context menu: its top leading corner there, or its bottom one where there is no room below.
    Point(Point),
}

/// What opened a menu, which says how it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOpenedBy {
    /// A key: it starts with its first item highlighted.
    Key,
    /// A press as it went down, which may be dragged onto an item and released there to choose it.
    Press,
    /// A press let go, which chooses nothing: only a key or a press on the menu itself does.
    Release,
}

impl MenuOpenedBy {
    /// A key, or else a press as it went down.
    #[must_use]
    pub const fn key_or_press(by_key: bool) -> Self {
        if by_key { Self::Key } else { Self::Press }
    }
}

/// How a menu opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuOpening {
    /// Where it opens from.
    pub from: MenuFrom,
    /// The room it stays inside: the app area less what covers it, such as an on-screen keyboard.
    pub within: Rect,
    /// What opened it.
    pub opened_by: MenuOpenedBy,
    /// When it opened.
    pub time: HostTime,
}

/// What a menu did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuResponse<K> {
    /// The event was the menu's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// The key of the item chosen, after which every menu closed.
    pub chosen: Option<K>,
    /// The menu closed.
    pub closed: bool,
}

impl<K> Default for MenuResponse<K> {
    fn default() -> Self {
        Self {
            taken: false,
            redraw: false,
            chosen: None,
            closed: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct LaidOutItem<K> {
    item: MenuItem<K>,
    top: f32,
    height: f32,
    label: Option<ParagraphLayout>,
    second_line: Option<ParagraphLayout>,
}

#[derive(Clone, Debug, PartialEq)]
struct Panel<K> {
    items: Vec<LaidOutItem<K>>,
    rect: Rect,
    checks: bool,
    padding: f32,
    highlighted: Option<usize>,
    opened_from: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ItemPlace {
    panel: usize,
    item: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Resting {
    OpensSubmenu(usize),
    ClosesSubmenu,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TypedToFind {
    text: String,
    at: HostTime,
}

/// A column of items in a panel that floats over everything but a dialog, with one level of submenu.
///
/// Its user opens it from a control or at a point, inside a room it never leaves, offers it every event first while
/// it is open, and turns the key of the item it answers as chosen into an action. It is highlighted by the mouse
/// and by the arrow keys, Home, End and letters typed, chosen by a press and release, Return or Space, and closed by
/// Escape, Tab, a press outside it or a choice. It takes no keyboard's focus: the focus stays where it was.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu<K> {
    id: ControlId,
    label: String,
    theme: Theme,
    room: Rect,
    panels: Vec<Panel<K>>,
    submenus: Vec<Panel<K>>,
    held: Option<ItemPlace>,
    opening_press: bool,
    resting: Option<(Resting, HostTime)>,
    typed: Option<TypedToFind>,
    appearance: BarAppearance,
    grows_from: Point,
}

impl<K: MenuItemKey> Menu<K> {
    /// Opens a menu of `content` as `opening` says, laying out its words with `fonts`.
    #[must_use]
    pub fn open(
        content: MenuContent<K>,
        opening: MenuOpening,
        theme: &Theme,
        fonts: &mut Fonts,
    ) -> Self {
        let room = placing::room_inside(opening.within, theme);
        let mut submenus = Vec::new();
        let items = content
            .items
            .into_iter()
            .map(|item| match item {
                MenuItem::Submenu { label, items } => {
                    submenus.push(placing::lay_out_panel(items, theme, fonts, room));
                    MenuItem::Submenu {
                        label,
                        items: Vec::new(),
                    }
                }
                other => other,
            })
            .collect();
        let mut panel = placing::lay_out_panel(items, theme, fonts, room);
        placing::place_panel(&mut panel, opening.from, room, theme);
        let grows_from = placing::nearest_edge_point(panel.rect, opening.from);
        if opening.opened_by == MenuOpenedBy::Key {
            panel.highlighted = keys::first_stop(&panel);
        }
        let mut appearance = BarAppearance::default();
        appearance.show(true, opening.time, theme.bar_motion);
        Self {
            id: content.id,
            label: content.label,
            theme: *theme,
            room,
            panels: vec![panel],
            submenus,
            held: None,
            opening_press: opening.opened_by == MenuOpenedBy::Press,
            resting: None,
            typed: None,
            appearance,
            grows_from,
        }
    }

    /// Whether it is open, rather than closing or closed.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.appearance.is_shown()
    }

    /// Closes every open menu at `time`. It goes as a bar of controls does, and takes nothing while it goes.
    pub fn close(&mut self, time: HostTime) {
        self.appearance.show(false, time, self.theme.bar_motion);
        self.held = None;
        self.resting = None;
    }

    /// Takes the events that are its own while it is open: the pointer anywhere, since a press outside it closes it
    /// and is taken, and the keys it moves among its items with.
    pub fn handle_event(&mut self, event: &HostEvent) -> MenuResponse<K> {
        if !self.is_open() {
            return MenuResponse::default();
        }
        let looks = self.looks();
        let mut response = match &event.kind {
            HostEventKind::Pointer(pointer) => self.take_pointer(pointer, event.time),
            HostEventKind::Key(key) => self.take_key(key, event.time),
            HostEventKind::Wake => {
                self.advance(event.time);
                MenuResponse::default()
            }
            _ => MenuResponse::default(),
        };
        if response.chosen.is_some() {
            response.closed = true;
        }
        if response.closed {
            self.close(event.time);
        }
        response.redraw |= response.closed || self.looks() != looks;
        response
    }

    /// Moves what moves with time on to `time`: a submenu the mouse rested on long enough opens, or closes.
    pub fn advance(&mut self, time: HostTime) {
        let Some((resting, since)) = self.resting else {
            return;
        };
        if time < self.rest_ends(since) {
            return;
        }
        self.resting = None;
        match resting {
            Resting::OpensSubmenu(item) => self.open_submenu(item, false),
            Resting::ClosesSubmenu => self.close_submenu(),
        }
    }

    /// Whether nothing of its own moves at `time`: shown wholly, or gone.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        self.appearance.is_still(time, self.theme.bar_motion) && self.resting.is_none()
    }

    /// Whether `point` lies on one of its open panels.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.is_open() && self.panel_at(point).is_some()
    }

    fn rest_ends(&self, since: HostTime) -> HostTime {
        HostTime(
            since.0 + std::time::Duration::from_millis(u64::from(self.theme.submenu_rest_millis)),
        )
    }

    fn panel_at(&self, point: Point) -> Option<usize> {
        (0..self.panels.len())
            .rev()
            .find(|&panel| self.panels[panel].rect.contains(point))
    }

    const fn top_panel(&self) -> usize {
        self.panels.len() - 1
    }

    fn looks(&self) -> (Vec<Option<usize>>, Option<ItemPlace>, usize) {
        (
            self.panels.iter().map(|panel| panel.highlighted).collect(),
            self.held,
            self.panels.len(),
        )
    }

    fn submenu_of(&self, item: usize) -> Option<usize> {
        let panel = self.panels.first()?;
        let place = panel.items[..item]
            .iter()
            .filter(|laid_out| matches!(laid_out.item, MenuItem::Submenu { .. }))
            .count();
        matches!(panel.items.get(item)?.item, MenuItem::Submenu { .. }).then_some(place)
    }

    fn open_submenu(&mut self, item: usize, highlight_first: bool) {
        let Some(submenu) = self.submenu_of(item) else {
            return;
        };
        if self.panels.len() > 1 && self.panels[1].opened_from == Some(item) {
            return;
        }
        self.panels.truncate(1);
        self.panels[0].highlighted = Some(item);
        let mut panel = self.submenus[submenu].clone();
        placing::place_submenu(&mut panel, (&self.panels[0], item), self.room, &self.theme);
        panel.opened_from = Some(item);
        if highlight_first {
            panel.highlighted = keys::first_stop(&panel);
        }
        self.panels.push(panel);
    }

    fn close_submenu(&mut self) {
        self.panels.truncate(1);
        if self.held.is_some_and(|held| held.panel > 0) {
            self.held = None;
        }
    }

    const fn submenu_is_open(&self) -> bool {
        self.panels.len() > 1
    }
}
