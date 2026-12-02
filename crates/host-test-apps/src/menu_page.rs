use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Menu,
    MenuContent, MenuFrom, MenuItem, MenuOpening, Role, Theme, opens_menu,
};
use text_layout::{Fonts, Paragraph, TextColours};

/// Where the menu page's menu button lies.
pub const MENU_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// How far the menu page's low menu button lies above the bottom of the page, from its own bottom.
pub const LOW_MENU_BUTTON_ABOVE_BOTTOM: f32 = 20.0;

const CHOSEN_LINE: Point = Point::new(20.0, 60.0);
const CHOSEN_ID: ControlId = ControlId::new("chosen", 0);
const FRUIT: MenuButton = MenuButton {
    id: ControlId::new("fruit button", 0),
    label: "Fruit",
};
const LOW_FRUIT: MenuButton = MenuButton {
    id: ControlId::new("low fruit button", 0),
    label: "Low Fruit",
};

#[derive(Clone, Copy, Debug)]
enum MenuPlace {
    Button(MenuButton),
    Point(Point),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MenuButton {
    id: ControlId,
    label: &'static str,
}

fn fruit() -> Vec<MenuItem<&'static str>> {
    vec![
        MenuItem::item("Apples", "Apples").checked(true),
        MenuItem::item("Apricots", "Apricots").with_second_line("Dried or fresh"),
        MenuItem::Section,
        MenuItem::item("Bananas", "Bananas").enabled(false),
        MenuItem::Submenu {
            label: "Berries".to_owned(),
            items: vec![
                MenuItem::item("Blackberries", "Blackberries"),
                MenuItem::item("Blueberries", "Blueberries"),
            ],
        },
        MenuItem::Section,
        MenuItem::item("Throw Away", "Throw Away").destructive(),
    ]
}

/// The menu page: a menu button labelled "Fruit" that opens a menu of fruit, another labelled "Low Fruit" near the
/// bottom of the page that opens the same items, a context menu of them at a secondary press anywhere else, and a
/// line that says which item was chosen last.
#[derive(Debug)]
pub struct MenuPage {
    menu: Option<Menu<&'static str>>,
    opened_from: Option<MenuButton>,
    chosen: Option<&'static str>,
    theme: Theme,
    within: Rect,
    time: HostTime,
}

impl MenuPage {
    pub const fn new() -> Self {
        Self {
            menu: None,
            opened_from: None,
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
                self.chosen = Some(chosen);
            }
            if response.taken || response.closed {
                return (response.taken, response.redraw);
            }
        }
        match &event.kind {
            HostEventKind::Key(key) if opens_menu(key) => {
                self.open(MenuPlace::Button(FRUIT), true, fonts);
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
            self.open(MenuPlace::Point(pointer.position), false, fonts);
            return (true, true);
        }
        let pressed = [FRUIT, LOW_FRUIT]
            .into_iter()
            .find(|button| self.button_rect(*button).contains(pointer.position));
        if let Some(button) = pressed {
            self.open(MenuPlace::Button(button), false, fonts);
            return (true, true);
        }
        (false, false)
    }

    fn low_menu_button(&self) -> Rect {
        let bottom = self.within.origin.y + self.within.size.height;
        Rect::new(
            Point::new(
                MENU_BUTTON.origin.x,
                bottom - LOW_MENU_BUTTON_ABOVE_BOTTOM - MENU_BUTTON.size.height,
            ),
            MENU_BUTTON.size,
        )
    }

    fn button_rect(&self, button: MenuButton) -> Rect {
        if button == LOW_FRUIT {
            self.low_menu_button()
        } else {
            MENU_BUTTON
        }
    }

    fn open(&mut self, place: MenuPlace, by_key: bool, fonts: &mut Fonts) {
        let (from, button) = match place {
            MenuPlace::Button(button) => {
                (MenuFrom::Control(self.button_rect(button)), Some(button))
            }
            MenuPlace::Point(point) => (MenuFrom::Point(point), None),
        };
        self.opened_from = button;
        self.menu = Some(Menu::open(
            MenuContent {
                id: ControlId::new("fruit menu", 0),
                label: button.unwrap_or(FRUIT).label.to_owned(),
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
        MENU_BUTTON.contains(point)
            || self.low_menu_button().contains(point)
            || self.menu.as_ref().is_some_and(|menu| menu.contains(point))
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
        let colours = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let style = theme.sizes.menu_item;
        for button in [FRUIT, LOW_FRUIT] {
            let rect = self.button_rect(button);
            display_list.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
                colour: theme.on_fill,
            });
            let label = fonts.lay_out_paragraph(Paragraph::plain(button.label, style), u16::MAX);
            label.draw(
                Point::new(rect.origin.x + 10.0, rect.origin.y + 5.0),
                colours,
                display_list,
            );
        }
        let chosen =
            fonts.lay_out_paragraph(Paragraph::plain(&self.chosen_words(), style), u16::MAX);
        chosen.draw(CHOSEN_LINE, colours, display_list);
        if let Some(menu) = self.menu.as_ref() {
            menu.draw(self.time, display_list);
        }
    }

    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let open = self.menu.as_ref().is_some_and(Menu::is_open);
        let parent = self.opened_from.unwrap_or(FRUIT);
        for button in [FRUIT, LOW_FRUIT] {
            descriptions.push(ControlDescription {
                id: button.id,
                parent: None,
                role: Role::MenuButton,
                label: button.label.to_owned(),
                value: None,
                rect: self.button_rect(button),
                states: ControlStates::NONE
                    .with_if(ControlState::Expanded, open && parent == button),
                place_in_set: None,
                problem: None,
            });
        }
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
            menu.describe(Some(parent.id), descriptions);
        }
    }
}
