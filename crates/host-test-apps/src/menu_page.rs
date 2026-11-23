use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent, KeyState, NamedKey,
    PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Menu,
    MenuContent, MenuFrom, MenuItem, MenuOpening, Role, Theme,
};
use text_layout::{Fonts, Paragraph, TextColours};

/// Where the menu page's menu button lies.
pub const MENU_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

const CHOSEN_LINE: Point = Point::new(20.0, 60.0);
const BUTTON_ID: ControlId = ControlId::new("fruit button", 0);
const CHOSEN_ID: ControlId = ControlId::new("chosen", 0);
const LABEL: &str = "Fruit";

fn fruit() -> Vec<MenuItem> {
    vec![
        MenuItem::item(1, "Apples").checked(true),
        MenuItem::item(2, "Apricots").with_second_line("Dried or fresh"),
        MenuItem::Section,
        MenuItem::item(3, "Bananas").enabled(false),
        MenuItem::Submenu {
            label: "Berries".to_owned(),
            items: vec![
                MenuItem::item(10, "Blackberries"),
                MenuItem::item(11, "Blueberries"),
            ],
        },
        MenuItem::Section,
        MenuItem::item(4, "Throw Away").destructive(),
    ]
}

const fn label_of(key: u32) -> &'static str {
    match key {
        1 => "Apples",
        2 => "Apricots",
        4 => "Throw Away",
        10 => "Blackberries",
        11 => "Blueberries",
        _ => "Bananas",
    }
}

/// The menu page: a menu button labelled "Fruit" that opens a menu of fruit, a context menu of the same items at a
/// secondary press anywhere else, and a line that says which item was chosen last.
#[derive(Debug)]
pub struct MenuPage {
    menu: Option<Menu>,
    chosen: Option<&'static str>,
    theme: Theme,
    within: Rect,
    time: HostTime,
}

impl MenuPage {
    pub const fn new() -> Self {
        Self {
            menu: None,
            chosen: None,
            theme: Theme::LIGHT,
            within: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            time: HostTime(std::time::Duration::ZERO),
        }
    }

    pub const fn place(&mut self, within: Rect, theme: &Theme) {
        self.within = within;
        self.theme = *theme;
    }

    /// Takes an event, and says whether it was its own and whether it looks different.
    pub fn handle_event(&mut self, event: &HostEvent, fonts: &mut Fonts) -> (bool, bool) {
        self.time = event.time;
        if let Some(menu) = self.menu.as_mut().filter(|menu| menu.is_open()) {
            let response = menu.handle_event(event);
            if let Some(chosen) = response.chosen {
                self.chosen = Some(label_of(chosen));
            }
            if response.taken || response.closed {
                return (response.taken, response.redraw);
            }
        }
        match &event.kind {
            HostEventKind::Key(key) if opens_menu(key) => {
                self.open(MenuFrom::Control(MENU_BUTTON), true, fonts);
                (true, true)
            }
            HostEventKind::Pointer(pointer) => self.take_pointer(pointer, fonts),
            _ => (false, false),
        }
    }

    fn take_pointer(&mut self, pointer: &PointerEvent, fonts: &mut Fonts) -> (bool, bool) {
        if pointer.phase != PointerPhase::Down {
            return (false, false);
        }
        if pointer.button == Some(PointerButton::Secondary) {
            self.open(MenuFrom::Point(pointer.position), false, fonts);
            return (true, true);
        }
        if MENU_BUTTON.contains(pointer.position) {
            self.open(MenuFrom::Control(MENU_BUTTON), false, fonts);
            return (true, true);
        }
        (false, false)
    }

    fn open(&mut self, from: MenuFrom, by_key: bool, fonts: &mut Fonts) {
        self.menu = Some(Menu::open(
            MenuContent {
                id: ControlId::new("fruit menu", 0),
                label: LABEL.to_owned(),
                items: fruit(),
            },
            MenuOpening {
                from,
                within: self.within,
                by_key,
                time: self.time,
            },
            self.theme,
            fonts,
        ));
    }

    pub fn advance(&mut self, time: HostTime) {
        self.time = time;
        if let Some(menu) = self.menu.as_mut() {
            menu.advance(time);
        }
        if self.menu.as_ref().is_some_and(|menu| menu.is_gone(time)) {
            self.menu = None;
        }
    }

    pub fn contains(&self, point: Point) -> bool {
        MENU_BUTTON.contains(point) || self.menu.as_ref().is_some_and(|menu| menu.contains(point))
    }

    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some(menu) = self.menu.as_mut() {
            menu.drain_requests(self.time, requests);
        }
    }

    fn chosen_words(&self) -> String {
        self.chosen.map_or_else(
            || "Nothing Chosen".to_owned(),
            |chosen| format!("Chose {chosen}"),
        )
    }

    pub fn draw(&self, fonts: &mut Fonts, display_list: &mut DisplayList) {
        let theme = &self.theme;
        display_list.push(DisplayItem::FillRoundedRect {
            rect: MENU_BUTTON,
            corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
            colour: theme.on_fill,
        });
        let colours = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let style = theme.sizes.menu_item;
        let label = fonts.lay_out_paragraph(Paragraph::plain(LABEL, style), u16::MAX);
        label.draw(
            Point::new(MENU_BUTTON.origin.x + 10.0, MENU_BUTTON.origin.y + 5.0),
            colours,
            display_list,
        );
        let chosen =
            fonts.lay_out_paragraph(Paragraph::plain(&self.chosen_words(), style), u16::MAX);
        chosen.draw(CHOSEN_LINE, colours, display_list);
        if let Some(menu) = self.menu.as_ref() {
            menu.draw(self.time, display_list);
        }
    }

    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let expanded = self.menu.as_ref().is_some_and(Menu::is_open);
        descriptions.push(ControlDescription {
            id: BUTTON_ID,
            parent: None,
            role: Role::MenuButton,
            label: LABEL.to_owned(),
            value: None,
            rect: MENU_BUTTON,
            states: ControlStates::NONE.with_if(ControlState::Expanded, expanded),
            place_in_set: None,
            problem: None,
        });
        descriptions.push(ControlDescription {
            id: CHOSEN_ID,
            parent: None,
            role: Role::Text,
            label: self.chosen_words(),
            value: None,
            rect: Rect::new(CHOSEN_LINE, Size::new(200.0, 18.0)),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
        if let Some(menu) = self.menu.as_ref() {
            menu.describe(Some(BUTTON_ID), descriptions);
        }
    }
}

fn opens_menu(key: &KeyEvent) -> bool {
    key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::ArrowDown | NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        }
}
