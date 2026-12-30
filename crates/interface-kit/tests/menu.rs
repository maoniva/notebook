use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HostEvent, HostEventKind, HostState, Key, KeyEvent, KeyState, Modifiers,
    NamedKey, PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlId, ControlState, DescribesControls, KitApp, KitParts,
    MENU_VERSIONS, MenuContent, MenuEvents, MenuFrom, MenuItem, MenuOpenedBy, MenuShown, Role,
    VersionOnEachPlatform, View, column, menu_wanting,
};
use reactive_values::{Reactive, Readable, derived, set_time_limit_clock};

use crate::support::{drawn, mouse_at};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const ROOM: Size = Size::new(400.0, 300.0);

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Chose(u32),
    Closed,
}

#[derive(Debug)]
pub struct Model {
    versions: VersionOnEachPlatform,
    open: Option<MenuShown<u32>>,
    chosen: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Values {
    versions: VersionOnEachPlatform,
    open: Reactive<Option<MenuShown<u32>>>,
    chosen: Reactive<String>,
}

pub type MenuApp = KitApp<Model, Values, Action>;

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Chose(key) => model.chosen = key.to_string(),
        Action::Closed => model.open = None,
    }
    model
}

fn close_as_the_window_loses_the_focus(_: &Model, event: &HostEvent) -> Option<Action> {
    (event.kind == HostEventKind::WindowFocus(false)).then_some(Action::Closed)
}

pub fn closed_from_outside(app: &mut MenuApp, millis: u64) {
    app.handle_event(at(millis, HostEventKind::WindowFocus(false)));
}

#[derive(Clone, Copy)]
struct FruitMenuProps {
    versions: VersionOnEachPlatform,
    open: Reactive<Option<MenuShown<u32>>>,
}

fn fruit_menu(props: FruitMenuProps) -> View<Action> {
    let open = props.open;
    menu_wanting(
        props.versions,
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
        FruitMenuProps {
            versions: values.versions,
            open: values.open,
        },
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
    open_on(from, state(app_area, 1.0), by_key)
}

pub fn open_on(from: MenuFrom, host_state: HostState, by_key: bool) -> MenuApp {
    open_holding(fruit(), from, host_state, by_key)
}

pub fn open_holding(
    items: Vec<MenuItem<u32>>,
    from: MenuFrom,
    host_state: HostState,
    by_key: bool,
) -> MenuApp {
    open_wanting(MENU_VERSIONS, items, from, host_state, by_key)
}

pub fn open_wanting(
    versions: VersionOnEachPlatform,
    items: Vec<MenuItem<u32>>,
    from: MenuFrom,
    host_state: HostState,
    by_key: bool,
) -> MenuApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            versions,
            open: Some(MenuShown {
                content: MenuContent {
                    id: ControlId::new("fruit", 0),
                    label: "Fruit".to_owned(),
                    items,
                },
                from,
                opened_by: MenuOpenedBy::key_or_press(by_key),
            }),
            chosen: "nothing".to_owned(),
        },
        make_values: |model: &Model| Values {
            versions: model.versions,
            open: Reactive::new("open menu", model.open.clone()),
            chosen: Reactive::new("chosen", model.chosen.clone()),
        },
        stamp_values: |model: &Model, values: &Values| {
            values.open.set(model.open.clone());
            values.chosen.set(model.chosen.clone());
        },
        root,
        apply,
        other_events: close_as_the_window_loses_the_focus,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host_state)));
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

pub fn described(app: &MenuApp) -> Vec<ControlDescription> {
    app.control_descriptions().as_slice().to_vec()
}

fn is_described(app: &MenuApp, label: &str) -> bool {
    (described(app).iter())
        .any(|description| description.role == Role::Menu && description.label == label)
}

fn is_open(app: &MenuApp) -> bool {
    is_described(app, "Fruit")
}

pub fn chosen(app: &MenuApp) -> String {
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

fn named(app: &mut MenuApp, key: NamedKey, millis: u64) -> EventOutcome {
    press_key(app, Key::Named(key), millis)
}

fn mouse(app: &mut MenuApp, millis: u64, phase: PointerPhase, x: f32, y: f32) -> EventOutcome {
    let outcome = mouse_at(app, millis, phase, x, y);
    app.draw_frame(frame_at(millis));
    outcome
}

#[test]
fn a_menu_opens_below_its_control_with_its_items_and_their_states() {
    let app = below_a_button();
    let descriptions = described(&app);
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (20.0, 50.0, 180.0, 162.0)
    );
    assert_eq!(
        rect_of(&app, Role::MenuItem, "Apples"),
        (25.0, 55.0, 170.0, 26.0)
    );
    assert_eq!(
        rect_of(&app, Role::MenuItem, "Bananas"),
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
    assert_eq!(highlighted(&app), Vec::<String>::new());
    assert!(is_open(&app));
}

#[test]
fn an_open_menu_takes_the_keys_that_type_before_the_text_under_it_until_it_closes() {
    let mut app = below_a_button();
    let open = app.takes_keys_before_text_input();

    named(&mut app, NamedKey::Escape, 10);

    assert_eq!((open, app.takes_keys_before_text_input()), (true, false));
}

#[test]
fn a_menu_opens_above_its_control_when_it_fits_only_there_and_stays_inside_the_room() {
    let app = open(
        MenuFrom::Control(Rect::new(Point::new(350.0, 250.0), Size::new(40.0, 26.0))),
        ROOM,
        false,
    );
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (212.0, 84.0, 180.0, 162.0)
    );
}

#[test]
fn a_menu_at_a_point_has_its_corner_there_or_its_bottom_corner_when_it_does_not_fit_below() {
    let app = open(MenuFrom::Point(Point::new(100.0, 40.0)), ROOM, false);
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (100.0, 40.0, 180.0, 162.0)
    );
    let app = open(MenuFrom::Point(Point::new(100.0, 200.0)), ROOM, false);
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (100.0, 38.0, 180.0, 162.0)
    );
}

#[test]
fn a_menu_taller_than_its_room_is_cut_to_the_room() {
    let short = Size::new(400.0, 120.0);
    let app = open(MenuFrom::Point(Point::new(10.0, 10.0)), short, false);
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (10.0, 8.0, 180.0, 104.0)
    );
}

#[test]
fn a_menu_in_a_room_narrower_than_its_least_width_is_as_wide_as_the_room() {
    let narrow = Size::new(150.0, 300.0);
    let app = open(MenuFrom::Point(Point::new(10.0, 10.0)), narrow, false);
    assert_eq!(
        rect_of(&app, Role::Menu, "Fruit"),
        (8.0, 10.0, 134.0, 162.0)
    );
}

#[test]
fn the_arrow_keys_go_round_the_items_skipping_section_lines_and_stopping_on_disabled_ones() {
    let mut app = below_a_button();
    let outcome = named(&mut app, NamedKey::ArrowDown, 10);
    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(highlighted(&app), ["Apples"]);
    named(&mut app, NamedKey::ArrowDown, 20);
    named(&mut app, NamedKey::ArrowDown, 30);
    assert_eq!(highlighted(&app), ["Bananas"]);
    named(&mut app, NamedKey::End, 40);
    assert_eq!(highlighted(&app), ["Throw Away"]);
    named(&mut app, NamedKey::ArrowDown, 50);
    assert_eq!(highlighted(&app), ["Apples"]);
    named(&mut app, NamedKey::ArrowUp, 60);
    assert_eq!(highlighted(&app), ["Throw Away"]);
    named(&mut app, NamedKey::Home, 70);
    assert_eq!(highlighted(&app), ["Apples"]);
}

#[test]
fn a_menu_opened_by_a_key_starts_with_its_first_item_highlighted() {
    let app = open(
        MenuFrom::Control(Rect::new(Point::new(20.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        true,
    );
    assert_eq!(highlighted(&app), ["Apples"]);
}

#[test]
fn return_chooses_the_highlighted_item_and_closes_but_never_a_disabled_one() {
    let mut app = below_a_button();
    named(&mut app, NamedKey::ArrowUp, 10);
    named(&mut app, NamedKey::ArrowUp, 20);
    named(&mut app, NamedKey::ArrowUp, 30);
    assert_eq!(highlighted(&app), ["Bananas"]);
    named(&mut app, NamedKey::Enter, 40);
    assert_eq!(chosen(&app), "nothing");
    assert!(is_open(&app));
    named(&mut app, NamedKey::ArrowUp, 50);
    press_key(&mut app, Key::Character(" ".to_owned()), 60);
    assert_eq!(chosen(&app), "2");
    assert!(!is_open(&app));
}

#[test]
fn typing_letters_highlights_the_next_item_that_starts_with_them() {
    let mut app = below_a_button();
    press_key(&mut app, Key::Character("a".to_owned()), 0);
    assert_eq!(highlighted(&app), ["Apples"]);
    press_key(&mut app, Key::Character("p".to_owned()), 300);
    press_key(&mut app, Key::Character("r".to_owned()), 600);
    assert_eq!(highlighted(&app), ["Apricots"]);
    press_key(&mut app, Key::Character("B".to_owned()), 2000);
    assert_eq!(highlighted(&app), ["Bananas"]);
    press_key(&mut app, Key::Character("b".to_owned()), 2100);
    assert_eq!(highlighted(&app), ["Berries"]);
}

#[test]
fn right_opens_a_submenu_beside_its_item_and_left_and_escape_close_one_menu_at_a_time() {
    let mut app = below_a_button();
    press_key(&mut app, Key::Character("be".to_owned()), 0);
    assert_eq!(highlighted(&app), ["Berries"]);
    named(&mut app, NamedKey::ArrowRight, 10);
    assert_eq!(
        rect_of(&app, Role::Menu, "Berries"),
        (196.0, 139.0, 180.0, 62.0)
    );
    assert!(
        find(&described(&app), Role::MenuItem, "Berries")
            .states
            .contains(ControlState::Expanded)
    );
    assert_eq!(highlighted(&app), ["Berries", "Blackberries"]);
    named(&mut app, NamedKey::ArrowLeft, 20);
    assert_eq!(highlighted(&app), ["Berries"]);
    named(&mut app, NamedKey::Enter, 30);
    named(&mut app, NamedKey::ArrowDown, 40);
    let outcome = named(&mut app, NamedKey::Escape, 50);
    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(highlighted(&app), ["Berries"]);
    named(&mut app, NamedKey::Escape, 60);
    assert!(!is_open(&app));
}

#[test]
fn a_submenu_with_no_room_on_the_trailing_side_opens_on_the_leading_side() {
    let mut app = open(
        MenuFrom::Control(Rect::new(Point::new(200.0, 20.0), Size::new(100.0, 26.0))),
        ROOM,
        true,
    );
    press_key(&mut app, Key::Character("be".to_owned()), 0);
    named(&mut app, NamedKey::ArrowRight, 10);
    assert_eq!(
        rect_of(&app, Role::Menu, "Berries"),
        (24.0, 139.0, 180.0, 62.0)
    );
}

#[test]
fn tab_closes_every_menu_and_is_left_for_the_focus() {
    let mut app = below_a_button();
    let outcome = named(&mut app, NamedKey::Tab, 10);
    assert_eq!(outcome, EventOutcome::Ignored);
    assert!(!is_open(&app));
}

#[test]
fn a_press_and_release_on_an_item_chooses_it_and_a_press_outside_closes_and_is_taken() {
    let mut app = below_a_button();
    mouse(&mut app, 0, PointerPhase::Move, 60.0, 95.0);
    assert_eq!(highlighted(&app), ["Apricots"]);
    mouse(&mut app, 10, PointerPhase::Down, 60.0, 95.0);
    mouse(&mut app, 20, PointerPhase::Up, 60.0, 95.0);
    assert_eq!(chosen(&app), "2");
    let mut app = below_a_button();
    let outside = mouse(&mut app, 10, PointerPhase::Down, 300.0, 280.0);
    assert_eq!(outside, EventOutcome::Handled);
    assert!(!is_open(&app));
    assert_eq!(chosen(&app), "nothing");
}

#[test]
fn the_mouse_never_highlights_a_disabled_item_and_a_release_on_one_chooses_nothing() {
    let mut app = below_a_button();
    mouse(&mut app, 0, PointerPhase::Move, 60.0, 130.0);
    assert_eq!(highlighted(&app), Vec::<String>::new());
    mouse(&mut app, 10, PointerPhase::Down, 60.0, 130.0);
    mouse(&mut app, 20, PointerPhase::Up, 60.0, 130.0);
    assert_eq!(chosen(&app), "nothing");
    assert!(is_open(&app));
}

#[test]
fn a_press_that_opened_the_menu_can_be_dragged_onto_an_item_and_released_to_choose_it() {
    let mut app = below_a_button();
    mouse(&mut app, 5, PointerPhase::Up, 60.0, 30.0);
    assert!(is_open(&app));
    let mut app = below_a_button();
    mouse(&mut app, 5, PointerPhase::Move, 60.0, 70.0);
    mouse(&mut app, 10, PointerPhase::Up, 60.0, 70.0);
    assert_eq!(chosen(&app), "1");
}

#[test]
fn the_mouse_resting_on_an_item_opens_its_submenu_and_resting_on_another_closes_it() {
    let mut app = below_a_button();
    mouse(&mut app, 0, PointerPhase::Move, 60.0, 157.0);
    app.draw_frame(frame_at(199));
    assert_eq!(highlighted(&app), ["Berries"]);
    assert!(!is_described(&app, "Berries"));
    app.draw_frame(frame_at(200));
    assert_eq!(rect_of(&app, Role::Menu, "Berries").0, 196.0);
    mouse(&mut app, 300, PointerPhase::Move, 60.0, 95.0);
    app.draw_frame(frame_at(500));
    assert_eq!(highlighted(&app), ["Apricots"]);
    assert!(!is_described(&app, "Berries"));
}

#[test]
fn choosing_in_a_submenu_gives_its_items_key_and_closes_every_menu() {
    let mut app = below_a_button();
    mouse(&mut app, 0, PointerPhase::Down, 60.0, 157.0);
    mouse(&mut app, 10, PointerPhase::Up, 60.0, 157.0);
    assert_eq!(
        rect_of(&app, Role::MenuItem, "Blueberries"),
        (201.0, 170.0, 170.0, 26.0)
    );
    mouse(&mut app, 20, PointerPhase::Down, 250.0, 180.0);
    mouse(&mut app, 30, PointerPhase::Up, 250.0, 180.0);
    assert_eq!(chosen(&app), "11");
    assert!(!is_open(&app));
}

#[test]
fn a_closed_menu_fades_out_with_a_mouse_and_takes_no_press_while_it_goes() {
    let mut app = below_a_button();
    press_key(&mut app, Key::Named(NamedKey::Escape), 100);
    let pressed = mouse(&mut app, 150, PointerPhase::Down, 60.0, 95.0);
    mouse(&mut app, 160, PointerPhase::Up, 60.0, 95.0);
    let going = drawn(&app.draw_frame(frame_at(200)));
    let gone = drawn(&app.draw_frame(frame_at(340)));

    assert_eq!(pressed, EventOutcome::Ignored);
    assert_eq!(chosen(&app), "nothing");
    assert_eq!((going.items().len(), gone.items().len()), (1, 0));
}
