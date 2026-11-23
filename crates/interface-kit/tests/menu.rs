use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey, PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, Menu, MenuContent, MenuFrom,
    MenuItem, MenuOpening, MenuResponse, Role, Theme,
};
use text_layout::Fonts;

use crate::support::mouse;

const ROOM: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 300.0));

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

fn fruit() -> Vec<MenuItem<u32>> {
    vec![
        MenuItem::item(1, "Apples").checked(true),
        MenuItem::item(2, "Apricots"),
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

fn open(from: MenuFrom, within: Rect, by_key: bool) -> Menu<u32> {
    Menu::open(
        MenuContent {
            id: ControlId::new("fruit", 0),
            label: "Fruit".to_owned(),
            items: fruit(),
        },
        MenuOpening {
            from,
            within,
            by_key,
            time: at(0),
        },
        Theme::LIGHT,
        &mut Fonts::bundled(),
    )
}

fn below_a_button() -> Menu<u32> {
    open(
        MenuFrom::Control(Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        false,
    )
}

fn described(menu: &Menu<u32>) -> Vec<ControlDescription> {
    let mut descriptions = ControlDescriptions::default();
    menu.describe(None, &mut descriptions);
    descriptions.as_slice().to_vec()
}

fn find<'a>(
    descriptions: &'a [ControlDescription],
    role: Role,
    label: &str,
) -> &'a ControlDescription {
    descriptions
        .iter()
        .find(|description| description.role == role && description.label == label)
        .unwrap_or_else(|| panic!("a {role:?} labelled {label} in {descriptions:?}"))
}

fn rect_of(menu: &Menu<u32>, role: Role, label: &str) -> (f32, f32, f32, f32) {
    let rect = find(&described(menu), role, label).rect;
    (
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn highlighted(menu: &Menu<u32>) -> Vec<String> {
    described(menu)
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.label.clone())
        .collect()
}

fn press_key(menu: &mut Menu<u32>, key: Key, millis: u64) -> MenuResponse<u32> {
    let text = match &key {
        Key::Character(text) => Some(text.clone()),
        Key::Named(_) => None,
    };
    menu.handle_event(&HostEvent {
        time: at(millis),
        kind: HostEventKind::Key(KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text,
        }),
    })
}

fn named(menu: &mut Menu<u32>, key: NamedKey) -> MenuResponse<u32> {
    press_key(menu, Key::Named(key), 10)
}

fn pointer(
    menu: &mut Menu<u32>,
    phase: PointerPhase,
    (x, y): (f32, f32),
    millis: u64,
) -> MenuResponse<u32> {
    menu.handle_event(&HostEvent {
        time: at(millis),
        kind: HostEventKind::Pointer(mouse(phase, x, y)),
    })
}

#[test]
fn a_menu_opens_below_its_control_with_its_items_and_their_states() {
    let menu = below_a_button();
    let descriptions = described(&menu);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (20.0, 50.0, 180.0, 162.0)
    );
    assert_eq!(
        rect_of(&menu, Role::MenuItem, "Apples"),
        (25.0, 55.0, 170.0, 26.0)
    );
    assert_eq!(
        rect_of(&menu, Role::MenuItem, "Bananas"),
        (25.0, 118.0, 170.0, 26.0)
    );
    assert!(
        find(&descriptions, Role::MenuItem, "Apples")
            .states
            .contains(ControlState::On)
    );
    assert!(
        find(&descriptions, Role::MenuItem, "Bananas")
            .states
            .contains(ControlState::Disabled)
    );
    assert!(
        find(&descriptions, Role::MenuItem, "Throw Away")
            .states
            .contains(ControlState::Destructive)
    );
    assert_eq!(highlighted(&menu), Vec::<String>::new());
    assert!(menu.is_open());
}

#[test]
fn a_menu_opens_above_its_control_when_it_fits_only_there_and_stays_inside_the_room() {
    let menu = open(
        MenuFrom::Control(Rect::new(Point::new(350.0, 250.0), Size::new(40.0, 26.0))),
        ROOM,
        false,
    );
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (212.0, 84.0, 180.0, 162.0)
    );
}

#[test]
fn a_menu_at_a_point_has_its_corner_there_or_its_bottom_corner_when_it_does_not_fit_below() {
    let menu = open(MenuFrom::Point(Point::new(100.0, 40.0)), ROOM, false);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (100.0, 40.0, 180.0, 162.0)
    );
    let menu = open(MenuFrom::Point(Point::new(100.0, 200.0)), ROOM, false);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (100.0, 38.0, 180.0, 162.0)
    );
}

#[test]
fn a_menu_taller_than_its_room_is_cut_to_the_room() {
    let short = Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 120.0));
    let menu = open(MenuFrom::Point(Point::new(10.0, 10.0)), short, false);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (10.0, 8.0, 180.0, 104.0)
    );
}

#[test]
fn a_menu_in_a_room_narrower_than_its_least_width_is_as_wide_as_the_room() {
    let narrow = Rect::new(Point::new(0.0, 0.0), Size::new(150.0, 300.0));
    let menu = open(MenuFrom::Point(Point::new(10.0, 10.0)), narrow, false);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (8.0, 10.0, 134.0, 162.0)
    );
}

#[test]
fn the_arrow_keys_go_round_the_items_skipping_section_lines_and_stopping_on_disabled_ones() {
    let mut menu = below_a_button();
    let response = named(&mut menu, NamedKey::ArrowDown);
    assert!(response.taken && response.redraw);
    assert_eq!(highlighted(&menu), ["Apples"]);
    named(&mut menu, NamedKey::ArrowDown);
    named(&mut menu, NamedKey::ArrowDown);
    assert_eq!(highlighted(&menu), ["Bananas"]);
    named(&mut menu, NamedKey::End);
    assert_eq!(highlighted(&menu), ["Throw Away"]);
    named(&mut menu, NamedKey::ArrowDown);
    assert_eq!(highlighted(&menu), ["Apples"]);
    named(&mut menu, NamedKey::ArrowUp);
    assert_eq!(highlighted(&menu), ["Throw Away"]);
    named(&mut menu, NamedKey::Home);
    assert_eq!(highlighted(&menu), ["Apples"]);
}

#[test]
fn a_menu_opened_by_a_key_starts_with_its_first_item_highlighted() {
    let menu = open(
        MenuFrom::Control(Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        true,
    );
    assert_eq!(highlighted(&menu), ["Apples"]);
}

#[test]
fn return_chooses_the_highlighted_item_and_closes_but_never_a_disabled_one() {
    let mut menu = below_a_button();
    named(&mut menu, NamedKey::ArrowUp);
    named(&mut menu, NamedKey::ArrowUp);
    named(&mut menu, NamedKey::ArrowUp);
    assert_eq!(highlighted(&menu), ["Bananas"]);
    let refused = named(&mut menu, NamedKey::Enter);
    assert_eq!(refused.chosen, None);
    assert!(menu.is_open());
    named(&mut menu, NamedKey::ArrowUp);
    let chosen = press_key(&mut menu, Key::Character(" ".to_owned()), 20);
    assert_eq!(chosen.chosen, Some(2));
    assert!(chosen.closed);
    assert!(!menu.is_open());
}

#[test]
fn typing_letters_highlights_the_next_item_that_starts_with_them() {
    let mut menu = below_a_button();
    press_key(&mut menu, Key::Character("a".to_owned()), 0);
    assert_eq!(highlighted(&menu), ["Apples"]);
    press_key(&mut menu, Key::Character("p".to_owned()), 300);
    press_key(&mut menu, Key::Character("r".to_owned()), 600);
    assert_eq!(highlighted(&menu), ["Apricots"]);
    press_key(&mut menu, Key::Character("B".to_owned()), 2000);
    assert_eq!(highlighted(&menu), ["Bananas"]);
    press_key(&mut menu, Key::Character("b".to_owned()), 2100);
    assert_eq!(highlighted(&menu), ["Berries"]);
}

#[test]
fn right_opens_a_submenu_beside_its_item_and_left_and_escape_close_one_menu_at_a_time() {
    let mut menu = below_a_button();
    press_key(&mut menu, Key::Character("be".to_owned()), 0);
    assert_eq!(highlighted(&menu), ["Berries"]);
    named(&mut menu, NamedKey::ArrowRight);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Berries"),
        (196.0, 139.0, 180.0, 62.0)
    );
    assert!(
        find(&described(&menu), Role::MenuItem, "Berries")
            .states
            .contains(ControlState::Expanded)
    );
    assert_eq!(highlighted(&menu), ["Berries", "Blackberries"]);
    named(&mut menu, NamedKey::ArrowLeft);
    assert_eq!(highlighted(&menu), ["Berries"]);
    named(&mut menu, NamedKey::Enter);
    named(&mut menu, NamedKey::ArrowDown);
    let response = named(&mut menu, NamedKey::Escape);
    assert!(response.taken && !response.closed);
    assert_eq!(highlighted(&menu), ["Berries"]);
    let response = named(&mut menu, NamedKey::Escape);
    assert!(response.closed);
    assert!(!menu.is_open());
}

#[test]
fn a_submenu_with_no_room_on_the_trailing_side_opens_on_the_leading_side() {
    let mut menu = open(
        MenuFrom::Control(Rect::new(Point::new(200.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        true,
    );
    press_key(&mut menu, Key::Character("be".to_owned()), 0);
    named(&mut menu, NamedKey::ArrowRight);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Berries"),
        (24.0, 139.0, 180.0, 62.0)
    );
}

#[test]
fn tab_closes_every_menu_and_is_left_for_the_focus() {
    let mut menu = below_a_button();
    let response = named(&mut menu, NamedKey::Tab);
    assert!(!response.taken && response.closed);
    assert!(!menu.is_open());
}

#[test]
fn a_press_and_release_on_an_item_chooses_it_and_a_press_outside_closes_and_is_taken() {
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Move, (60.0, 95.0), 0);
    assert_eq!(highlighted(&menu), ["Apricots"]);
    pointer(&mut menu, PointerPhase::Down, (60.0, 95.0), 10);
    let released = pointer(&mut menu, PointerPhase::Up, (60.0, 95.0), 20);
    assert_eq!(released.chosen, Some(2));
    let mut menu = below_a_button();
    let outside = pointer(&mut menu, PointerPhase::Down, (300.0, 280.0), 10);
    assert!(outside.taken && outside.closed);
    assert_eq!(outside.chosen, None);
}

#[test]
fn the_mouse_never_highlights_a_disabled_item_and_a_release_on_one_chooses_nothing() {
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Move, (60.0, 130.0), 0);
    assert_eq!(highlighted(&menu), Vec::<String>::new());
    pointer(&mut menu, PointerPhase::Down, (60.0, 130.0), 10);
    let released = pointer(&mut menu, PointerPhase::Up, (60.0, 130.0), 20);
    assert_eq!(released.chosen, None);
    assert!(menu.is_open());
}

#[test]
fn a_press_that_opened_the_menu_can_be_dragged_onto_an_item_and_released_to_choose_it() {
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Up, (60.0, 30.0), 5);
    assert!(menu.is_open());
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Move, (60.0, 70.0), 5);
    let released = pointer(&mut menu, PointerPhase::Up, (60.0, 70.0), 10);
    assert_eq!(released.chosen, Some(1));
}

#[test]
fn the_mouse_resting_on_an_item_opens_its_submenu_and_resting_on_another_closes_it() {
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Move, (60.0, 157.0), 0);
    assert_eq!(menu.wake_at(), Some(at(200)));
    menu.advance(at(199));
    assert_eq!(highlighted(&menu), ["Berries"]);
    menu.advance(at(200));
    assert_eq!(rect_of(&menu, Role::Menu, "Berries").0, 196.0);
    pointer(&mut menu, PointerPhase::Move, (60.0, 95.0), 300);
    menu.advance(at(500));
    assert_eq!(highlighted(&menu), ["Apricots"]);
    assert!(
        !described(&menu)
            .iter()
            .any(|description| description.role == Role::Menu && description.label == "Berries")
    );
}

#[test]
fn choosing_in_a_submenu_gives_its_items_key_and_closes_every_menu() {
    let mut menu = below_a_button();
    pointer(&mut menu, PointerPhase::Down, (60.0, 157.0), 0);
    pointer(&mut menu, PointerPhase::Up, (60.0, 157.0), 10);
    assert_eq!(
        rect_of(&menu, Role::MenuItem, "Blueberries"),
        (201.0, 170.0, 170.0, 26.0)
    );
    pointer(&mut menu, PointerPhase::Down, (250.0, 180.0), 20);
    let released = pointer(&mut menu, PointerPhase::Up, (250.0, 180.0), 30);
    assert_eq!(released.chosen, Some(11));
    assert!(!menu.is_open());
}

#[test]
fn a_closed_menu_fades_out_with_a_mouse_and_takes_no_press_while_it_goes() {
    let mut menu = below_a_button();
    menu.close(at(100));
    assert!(!menu.is_still(at(200)));
    let pressed = pointer(&mut menu, PointerPhase::Down, (60.0, 95.0), 150);
    assert!(!pressed.taken);
    assert!(menu.is_still(at(340)));
}
