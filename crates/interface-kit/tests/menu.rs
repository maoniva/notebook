use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HostEvent, HostEventKind, Key, KeyEvent, KeyState, Modifiers, NamedKey,
    PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlId, ControlState, DescribesControls, KitApp, KitParts, MenuContent,
    MenuEvents, MenuFrom, MenuItem, MenuShown, Role, View, column, menu,
};
use reactive_values::{Reactive, Readable, derived, set_time_limit_clock};

use crate::support::{drawn, mouse_at};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const ROOM: Size = Size::new(400.0, 300.0);

#[derive(Clone, Copy, Debug)]
enum Action {
    Chose(u32),
    Closed,
}

#[derive(Debug)]
struct Model {
    open: Option<MenuShown<u32>>,
    chosen: String,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    open: Reactive<Option<MenuShown<u32>>>,
    chosen: Reactive<String>,
}

type MenuApp = KitApp<Model, Values, Action>;

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Chose(key) => model.chosen = key.to_string(),
        Action::Closed => model.open = None,
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

#[derive(Clone, Copy)]
struct FruitMenuProps {
    open: Reactive<Option<MenuShown<u32>>>,
}

fn fruit_menu(props: FruitMenuProps) -> View<Action> {
    let open = props.open;
    menu(
        derived("fruit menu shown", move || {
            open.get().unwrap_or_else(MenuShown::empty)
        }),
        MenuEvents {
            chosen: Action::Chose,
            closed: || Action::Closed,
        },
    )
}

fn root(values: &Values) -> View<Action> {
    let chosen = column(())
        .named("chosen")
        .describe(Role::Text, "Chosen")
        .describe_value(values.chosen);
    column((chosen,)).named("root").overlay(
        values.open.map(Option::is_some),
        "fruit menu",
        FruitMenuProps { open: values.open },
        fruit_menu,
    )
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

fn open(from: MenuFrom, app_area: Size, by_key: bool) -> MenuApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            open: Some(MenuShown {
                content: MenuContent {
                    id: ControlId::new("fruit", 0),
                    label: "Fruit".to_owned(),
                    items: fruit(),
                },
                from,
                by_key,
            }),
            chosen: "nothing".to_owned(),
        },
        make_values: |model: &Model| Values {
            open: Reactive::new("open menu", model.open.clone()),
            chosen: Reactive::new("chosen", model.chosen.clone()),
        },
        stamp_values: |model: &Model, values: &Values| {
            values.open.set(model.open.clone());
            values.chosen.set(model.chosen.clone());
        },
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(state(app_area, 1.0))));
    app.draw_frame(frame_at(0));
    app
}

fn below_a_button() -> MenuApp {
    open(
        MenuFrom::Control(Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        false,
    )
}

fn described(app: &MenuApp) -> Vec<ControlDescription> {
    app.control_descriptions().as_slice().to_vec()
}

fn is_described(app: &MenuApp, label: &str) -> bool {
    (described(app).iter())
        .any(|description| description.role == Role::Menu && description.label == label)
}

fn is_open(app: &MenuApp) -> bool {
    is_described(app, "Fruit")
}

fn chosen(app: &MenuApp) -> String {
    find(&described(app), Role::Text, "Chosen")
        .value
        .clone()
        .expect("what was chosen is described")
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

fn rect_of(app: &MenuApp, role: Role, label: &str) -> (f32, f32, f32, f32) {
    let rect = find(&described(app), role, label).rect;
    (
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn highlighted(app: &MenuApp) -> Vec<String> {
    described(app)
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.label.clone())
        .collect()
}

fn press_key(app: &mut MenuApp, key: Key, millis: u64) -> EventOutcome {
    let text = match &key {
        Key::Character(text) => Some(text.clone()),
        Key::Named(_) => None,
    };
    let outcome = app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text,
        }),
    ));
    app.draw_frame(frame_at(millis));
    outcome
}

fn named(app: &mut MenuApp, key: NamedKey) -> EventOutcome {
    press_key(app, Key::Named(key), 10)
}

fn mouse(app: &mut MenuApp, millis: u64, phase: PointerPhase, x: f32, y: f32) -> EventOutcome {
    let outcome = mouse_at(app, millis, phase, x, y);
    app.draw_frame(frame_at(millis));
    outcome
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
    assert!(is_open(&menu));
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
    let short = Size::new(400.0, 120.0);
    let menu = open(MenuFrom::Point(Point::new(10.0, 10.0)), short, false);
    assert_eq!(
        rect_of(&menu, Role::Menu, "Fruit"),
        (10.0, 8.0, 180.0, 104.0)
    );
}

#[test]
fn a_menu_in_a_room_narrower_than_its_least_width_is_as_wide_as_the_room() {
    let narrow = Size::new(150.0, 300.0);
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
    assert_eq!(response, EventOutcome::Handled);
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
    named(&mut menu, NamedKey::Enter);
    assert_eq!(chosen(&menu), "nothing");
    assert!(is_open(&menu));
    named(&mut menu, NamedKey::ArrowUp);
    press_key(&mut menu, Key::Character(" ".to_owned()), 20);
    assert_eq!(chosen(&menu), "2");
    assert!(!is_open(&menu));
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
    assert_eq!(response, EventOutcome::Handled);
    assert_eq!(highlighted(&menu), ["Berries"]);
    named(&mut menu, NamedKey::Escape);
    assert!(!is_open(&menu));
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
    assert_eq!(response, EventOutcome::Ignored);
    assert!(!is_open(&menu));
}

#[test]
fn a_press_and_release_on_an_item_chooses_it_and_a_press_outside_closes_and_is_taken() {
    let mut menu = below_a_button();
    mouse(&mut menu, 0, PointerPhase::Move, 60.0, 95.0);
    assert_eq!(highlighted(&menu), ["Apricots"]);
    mouse(&mut menu, 10, PointerPhase::Down, 60.0, 95.0);
    mouse(&mut menu, 20, PointerPhase::Up, 60.0, 95.0);
    assert_eq!(chosen(&menu), "2");
    let mut menu = below_a_button();
    let outside = mouse(&mut menu, 10, PointerPhase::Down, 300.0, 280.0);
    assert_eq!(outside, EventOutcome::Handled);
    assert!(!is_open(&menu));
    assert_eq!(chosen(&menu), "nothing");
}

#[test]
fn the_mouse_never_highlights_a_disabled_item_and_a_release_on_one_chooses_nothing() {
    let mut menu = below_a_button();
    mouse(&mut menu, 0, PointerPhase::Move, 60.0, 130.0);
    assert_eq!(highlighted(&menu), Vec::<String>::new());
    mouse(&mut menu, 10, PointerPhase::Down, 60.0, 130.0);
    mouse(&mut menu, 20, PointerPhase::Up, 60.0, 130.0);
    assert_eq!(chosen(&menu), "nothing");
    assert!(is_open(&menu));
}

#[test]
fn a_press_that_opened_the_menu_can_be_dragged_onto_an_item_and_released_to_choose_it() {
    let mut menu = below_a_button();
    mouse(&mut menu, 5, PointerPhase::Up, 60.0, 30.0);
    assert!(is_open(&menu));
    let mut menu = below_a_button();
    mouse(&mut menu, 5, PointerPhase::Move, 60.0, 70.0);
    mouse(&mut menu, 10, PointerPhase::Up, 60.0, 70.0);
    assert_eq!(chosen(&menu), "1");
}

#[test]
fn the_mouse_resting_on_an_item_opens_its_submenu_and_resting_on_another_closes_it() {
    let mut menu = below_a_button();
    mouse(&mut menu, 0, PointerPhase::Move, 60.0, 157.0);
    menu.draw_frame(frame_at(199));
    assert_eq!(highlighted(&menu), ["Berries"]);
    assert!(!is_described(&menu, "Berries"));
    menu.draw_frame(frame_at(200));
    assert_eq!(rect_of(&menu, Role::Menu, "Berries").0, 196.0);
    mouse(&mut menu, 300, PointerPhase::Move, 60.0, 95.0);
    menu.draw_frame(frame_at(500));
    assert_eq!(highlighted(&menu), ["Apricots"]);
    assert!(!is_described(&menu, "Berries"));
}

#[test]
fn choosing_in_a_submenu_gives_its_items_key_and_closes_every_menu() {
    let mut menu = below_a_button();
    mouse(&mut menu, 0, PointerPhase::Down, 60.0, 157.0);
    mouse(&mut menu, 10, PointerPhase::Up, 60.0, 157.0);
    assert_eq!(
        rect_of(&menu, Role::MenuItem, "Blueberries"),
        (201.0, 170.0, 170.0, 26.0)
    );
    mouse(&mut menu, 20, PointerPhase::Down, 250.0, 180.0);
    mouse(&mut menu, 30, PointerPhase::Up, 250.0, 180.0);
    assert_eq!(chosen(&menu), "11");
    assert!(!is_open(&menu));
}

#[test]
fn a_closed_menu_fades_out_with_a_mouse_and_takes_no_press_while_it_goes() {
    let mut menu = below_a_button();
    press_key(&mut menu, Key::Named(NamedKey::Escape), 100);
    let pressed = mouse(&mut menu, 150, PointerPhase::Down, 60.0, 95.0);
    mouse(&mut menu, 160, PointerPhase::Up, 60.0, 95.0);
    let going = drawn(&menu.draw_frame(frame_at(200)));
    let gone = drawn(&menu.draw_frame(frame_at(340)));

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(chosen(&menu), "nothing");
    assert_eq!((going.items().len(), gone.items().len()), (1, 0));
}
