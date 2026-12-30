use drawing::{DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{HitKind, KeyEvent};
use interface_kit::{
    ControlId, ControlState, ControlStates, DrawContext, Length, MENU_VERSIONS, MenuContent,
    MenuEvents, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, Placing, Property, Role, Style,
    TextLook, Theme, Version, VersionOnEachPlatform, View, column, menu_wanting, opens_menu, text,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::list_page::PAPER;

/// Where the menu page's menu button lies.
pub const MENU_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the menu page's menu button lies whose menu is the kit's on an iPhone too.
pub const OUR_MENU_BUTTON: Rect = Rect::new(Point::new(260.0, 20.0), Size::new(120.0, 28.0));

const OURS_ON_IOS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Drawn,
    ..MENU_VERSIONS
};

/// How far the menu page's low menu button lies above the bottom of the page, from its own bottom.
pub const LOW_MENU_BUTTON_ABOVE_BOTTOM: f32 = 20.0;

const CHOSEN_LINE: Point = Point::new(20.0, 60.0);

/// Which of the menu page's menus is open: one of its three buttons', or the context menu's at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuPlace {
    /// The menu of the button labelled "Fruit".
    Fruit,
    /// The menu of the button labelled "Low Fruit".
    LowFruit,
    /// The menu of the button labelled "Our Fruit", which is the kit's on an iPhone too.
    OurFruit,
    /// The menu of the button labelled "Fruit" inside an overlay, with the place of that button in the app area.
    InOverlay(Rect),
    /// The context menu at a point of the app area.
    Point(Point),
}

/// The menu page's open menu, and whether a key opened it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenMenu {
    /// Which menu.
    pub place: MenuPlace,
    /// Whether a key opened it.
    pub by_key: bool,
}

/// The menu page's values: its open menu, the words of the item chosen last and the app area's height.
#[derive(Clone, Copy, Debug)]
pub struct MenuPageValues {
    pub open: Reactive<Option<OpenMenu>>,
    pub chosen: Reactive<String>,
    pub area_height: Reactive<f32>,
}

/// The words of the menu page's line of the item chosen last.
pub fn chosen_words(chosen: Option<&str>) -> String {
    chosen.map_or_else(
        || "Nothing Chosen".to_owned(),
        |chosen| format!("Chose {chosen}"),
    )
}

fn low_menu_button(area_height: f32) -> Rect {
    Rect::new(
        Point::new(
            MENU_BUTTON.origin.x,
            area_height - LOW_MENU_BUTTON_ABOVE_BOTTOM - MENU_BUTTON.size.height,
        ),
        MENU_BUTTON.size,
    )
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

pub const LABEL: TextLook = TextLook {
    paragraph: Theme::LIGHT.sizes.menu_item,
    ink: Theme::LIGHT.ink,
};

pub fn fill_paper(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: PAPER,
    });
}

fn fill_button(context: &DrawContext, display_list: &mut DisplayList) {
    let theme = Theme::LIGHT;
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
        colour: theme.on_fill,
    });
}

/// The style of a view `size` large around words inset from its top left, as a page's button is.
pub const fn style_around_words(size: Size) -> Style {
    Style {
        width: Length::Fixed(size.width),
        height: Length::Fixed(size.height),
        padding: Insets::new(5.0, 10.0, 0.0, 10.0),
        ..Style::COLUMN
    }
}

/// A button of the pages that open overlays, drawn and laid out as they were before the views: its label 10 from its
/// leading edge and 5 from its top.
pub fn page_button(name: &'static str, label: &'static str, rect: Rect) -> View<ControlsAction> {
    column((text(LABEL, label),))
        .named(name)
        .style(Style {
            placing: Placing::At(rect.origin),
            ..style_around_words(rect.size)
        })
        .draw(fill_button)
        .hit_kind(HitKind::Control)
}

/// A line of words at `origin`, `width` wide, described as text.
pub fn page_line(
    name: &'static str,
    words: impl Property<String> + Copy,
    origin: Point,
    width: f32,
) -> View<ControlsAction> {
    column((text(LABEL, words),))
        .named(name)
        .style(Style {
            placing: Placing::At(origin),
            width: Length::Fixed(width),
            height: Length::Fixed(18.0),
            ..Style::COLUMN
        })
        .describe(Role::Text, words)
}

pub const FILLS_ITS_PARENT: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

#[derive(Clone, Copy)]
struct MenuProps {
    versions: VersionOnEachPlatform,
    values: MenuPageValues,
}

fn fruit_menu(props: MenuProps) -> View<ControlsAction> {
    let MenuPageValues {
        open, area_height, ..
    } = props.values;
    let shown = derived("fruit menu shown", move || {
        let open = open.get().unwrap_or(OpenMenu {
            place: MenuPlace::Fruit,
            by_key: false,
        });
        let (from, label) = match open.place {
            MenuPlace::Fruit => (MenuFrom::Control(MENU_BUTTON), "Fruit"),
            MenuPlace::LowFruit => (
                MenuFrom::Control(low_menu_button(area_height.get())),
                "Low Fruit",
            ),
            MenuPlace::OurFruit => (MenuFrom::Control(OUR_MENU_BUTTON), "Our Fruit"),
            MenuPlace::InOverlay(button) => (MenuFrom::Control(button), "Fruit"),
            MenuPlace::Point(point) => (MenuFrom::Point(point), "Fruit"),
        };
        MenuShown {
            content: MenuContent {
                id: ControlId::new("fruit menu", 0),
                label: label.to_owned(),
                items: fruit(),
            },
            from,
            opened_by: MenuOpenedBy::key_or_press(open.by_key),
        }
    });
    menu_wanting(
        props.versions,
        shown,
        MenuEvents {
            chosen: ControlsAction::MenuChose,
            closed: || ControlsAction::MenuClosed,
        },
    )
}

const fn is_open_in_overlay(open: Option<OpenMenu>) -> bool {
    matches!(
        open,
        Some(OpenMenu {
            place: MenuPlace::InOverlay(_),
            ..
        })
    )
}

fn opens(place: MenuPlace) -> fn(&Option<OpenMenu>) -> bool {
    match place {
        MenuPlace::Fruit => |open| open.is_some_and(|open| open.place == MenuPlace::Fruit),
        MenuPlace::LowFruit => |open| open.is_some_and(|open| open.place == MenuPlace::LowFruit),
        MenuPlace::OurFruit => |open| open.is_some_and(|open| open.place == MenuPlace::OurFruit),
        MenuPlace::InOverlay(_) => |open| is_open_in_overlay(*open),
        MenuPlace::Point(_) => {
            |open| open.is_some_and(|open| matches!(open.place, MenuPlace::Point(_)))
        }
    }
}

fn expanded_while(place: MenuPlace) -> fn(&Option<OpenMenu>) -> ControlStates {
    match place {
        MenuPlace::LowFruit => |open| {
            ControlStates::NONE.with_if(ControlState::Expanded, opens(MenuPlace::LowFruit)(open))
        },
        MenuPlace::OurFruit => |open| {
            ControlStates::NONE.with_if(ControlState::Expanded, opens(MenuPlace::OurFruit)(open))
        },
        MenuPlace::InOverlay(_) => |open| {
            let in_overlay = is_open_in_overlay(*open);
            ControlStates::NONE.with_if(ControlState::Expanded, in_overlay)
        },
        MenuPlace::Fruit | MenuPlace::Point(_) => |open| {
            let fruit = opens(MenuPlace::Fruit)(open)
                || opens(MenuPlace::Point(Point::new(0.0, 0.0)))(open);
            ControlStates::NONE.with_if(ControlState::Expanded, fruit)
        },
    }
}

/// `button` as the menu button labelled `label` that opens the menu of fruit at `place`.
pub fn opening_fruit_menu(
    button: View<ControlsAction>,
    values: MenuPageValues,
    place: MenuPlace,
    label: &'static str,
) -> View<ControlsAction> {
    let open = values.open;
    let versions = match place {
        MenuPlace::OurFruit => OURS_ON_IOS,
        _ => MENU_VERSIONS,
    };
    button
        .describe(Role::MenuButton, label)
        .describe_states_from(open, expanded_while(place))
        .on_press(ControlsAction::MenuOpened(OpenMenu {
            place,
            by_key: false,
        }))
        .overlay(
            open.map(opens(place)),
            "fruit menu",
            MenuProps { versions, values },
            fruit_menu,
        )
}

fn menu_button(
    values: MenuPageValues,
    place: MenuPlace,
    name: &'static str,
    label: &'static str,
    rect: Rect,
) -> View<ControlsAction> {
    opening_fruit_menu(page_button(name, label, rect), values, place, label)
}

/// The action that opens the menu at `place` by `key`, when it is one that opens a menu.
pub fn menu_opened_by_key(place: MenuPlace, key: &KeyEvent) -> Option<ControlsAction> {
    opens_menu(key).then_some(ControlsAction::MenuOpened(OpenMenu {
        place,
        by_key: true,
    }))
}

fn low_place(height: f32) -> Style {
    let rect = low_menu_button(height);
    Style {
        placing: Placing::At(rect.origin),
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        padding: Insets::new(5.0, 10.0, 0.0, 10.0),
        ..Style::COLUMN
    }
}

/// The menu page: a menu button labelled "Fruit" that opens a menu of fruit, another labelled "Low Fruit" near the
/// bottom of the page that opens the same items, a third labelled "Our Fruit" whose menu of them is the kit's on an
/// iPhone whose platform shows menus too, a context menu of them at a secondary press anywhere else, and a
/// line that says which item was chosen last. Each menu is an overlay of the view it opens from.
pub fn menu_page(values: MenuPageValues) -> View<ControlsAction> {
    let context_place = MenuPlace::Point(Point::new(0.0, 0.0));
    column((
        menu_button(
            values,
            MenuPlace::Fruit,
            "fruit button",
            "Fruit",
            MENU_BUTTON,
        ),
        menu_button(
            values,
            MenuPlace::LowFruit,
            "low fruit button",
            "Low Fruit",
            MENU_BUTTON,
        )
        .style_from(values.area_height, |height| low_place(*height)),
        menu_button(
            values,
            MenuPlace::OurFruit,
            "our fruit button",
            "Our Fruit",
            OUR_MENU_BUTTON,
        ),
        page_line("chosen", values.chosen, CHOSEN_LINE, 200.0),
    ))
    .named("menu page")
    .style(FILLS_ITS_PARENT)
    .draw(fill_paper)
    .on_key(|key| menu_opened_by_key(MenuPlace::Fruit, key))
    .on_secondary_press(|point| {
        ControlsAction::MenuOpened(OpenMenu {
            place: MenuPlace::Point(point),
            by_key: false,
        })
    })
    .overlay(
        values.open.map(opens(context_place)),
        "fruit context menu",
        MenuProps {
            versions: MENU_VERSIONS,
            values,
        },
        fruit_menu,
    )
}
