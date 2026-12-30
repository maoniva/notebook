use geometry::Point;
use host_contract::{App, EventOutcome, HitKind, Key, NamedKey, PointerPhase};
use interface_kit::{
    ControlId, DescribesControls, KitApp, MenuContent, MenuEvents, MenuFrom, MenuItem,
    MenuOpenedBy, MenuShown, OverlayOfViews, Placing, Style, View, column, menu,
};
use reactive_values::Reactive;

use crate::support::{NoProps, click, mouse_at};
use crate::view_tree::frame_at;
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, focused, letter, log_view, logged, press_key,
    slow_to_go, started_with_window_focus, tab,
};

const PANEL_X: f32 = 110.0;
const OPENER_X: f32 = 10.0;
const TO_MENU_Y: f32 = 10.0;
const TO_UPPER_Y: f32 = 30.0;
const SHUT_LOWER_Y: f32 = 50.0;
const UPPER_BUTTON_X: f32 = 210.0;

fn one_item_menu(_: NoProps) -> View<Logged> {
    menu(
        Reactive::new(
            "menu shown",
            MenuShown {
                content: MenuContent {
                    id: ControlId::new("menu", 0),
                    label: "Menu".to_owned(),
                    items: vec![MenuItem::item("keep", "Keep")],
                },
                from: MenuFrom::Point(Point::new(200.0, 100.0)),
                opened_by: MenuOpenedBy::Press,
            },
        ),
        MenuEvents {
            chosen: Logged::Pressed,
            closed: || Logged::Pressed("shut menu"),
        },
    )
}

const fn placed_at(x: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, 0.0)),
        ..Style::COLUMN
    }
}

fn upper_overlay(_: NoProps) -> View<Logged> {
    column((
        column((described_button("in upper", "in upper", BUTTON),)).style(placed_at(200.0)),
        slow_to_go(),
    ))
    .style(Style::WHOLE_AREA)
}

fn lower_overlay(values: Values) -> View<Logged> {
    column((
        column((
            described_button("to menu", "open menu", BUTTON).overlay(
                values
                    .log
                    .map(|log| log.pressed_since("open menu", "shut menu")),
                "menu overlay",
                NoProps,
                one_item_menu,
            ),
            described_button("to upper", "open upper", BUTTON).overlay_of_views(
                values
                    .log
                    .map(|log| log.pressed_since("open upper", "shut upper")),
                "upper overlay",
                NoProps,
                OverlayOfViews {
                    set_up: upper_overlay,
                    close: Logged::Pressed("shut upper"),
                },
            ),
            described_button("shut", "shut lower", BUTTON),
        ))
        .style(placed_at(100.0)),
        slow_to_go(),
    ))
    .style(Style::WHOLE_AREA)
}

fn lower_overlay_focused_as_it_opens(values: Values) -> View<Logged> {
    column((
        lower_overlay(values),
        described_button("first focused", "first focused", BUTTON).focused_at_start(),
    ))
    .style(Style::WHOLE_AREA)
}

fn page(values: &Values) -> View<Logged> {
    page_opening(values, lower_overlay)
}

fn page_with_a_lower_overlay_focused_as_it_opens(values: &Values) -> View<Logged> {
    page_opening(values, lower_overlay_focused_as_it_opens)
}

fn page_opening(values: &Values, set_up: fn(Values) -> View<Logged>) -> View<Logged> {
    column((
        described_button("opener", "open lower", BUTTON).overlay_of_views(
            values.log.map(|log| {
                log.pressed_since("open lower", "shut lower")
                    && log.app_key_was_pressed_an_even_number_of_times()
            }),
            "lower overlay",
            *values,
            OverlayOfViews {
                set_up,
                close: Logged::Pressed("shut lower"),
            },
        ),
        log_view(values),
    ))
    .named("root")
}

fn started_with_the_lower_overlay_open() -> KitApp<Model, Values, Logged> {
    let mut app = started_with_window_focus(page);
    click(&mut app, 10, OPENER_X, 10.0);
    app
}

fn control_a_view_is_described_inside(
    app: &KitApp<Model, Values, Logged>,
    name: &'static str,
) -> Option<ControlId> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new(name, 0))
        .and_then(|description| description.parent)
}

fn describes(app: &KitApp<Model, Values, Logged>, name: &'static str) -> bool {
    app.control_descriptions()
        .as_slice()
        .iter()
        .any(|description| description.id == ControlId::new(name, 0))
}

#[test]
fn an_overlay_opened_from_inside_another_is_described_inside_its_opener() {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_MENU_Y);

    assert_eq!(
        control_a_view_is_described_inside(&app, "to menu"),
        Some(ControlId::new("opener", 0))
    );
    assert_eq!(
        control_a_view_is_described_inside(&app, "menu"),
        Some(ControlId::new("to menu", 0))
    );
}

#[test]
fn escape_closes_overlays_of_views_one_inside_another_one_by_one_each_giving_the_focus_to_its_opener()
 {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    press_key(&mut app, 30, tab());
    let in_the_upper = focused(&app);
    press_key(&mut app, 40, Key::Named(NamedKey::Escape));
    let once_the_upper_closed = focused(&app);
    let lower_is_open = describes(&app, "to menu");
    press_key(&mut app, 50, Key::Named(NamedKey::Escape));

    assert_eq!(in_the_upper, vec![ControlId::new("in upper", 0)]);
    assert_eq!(once_the_upper_closed, vec![ControlId::new("to upper", 0)]);
    assert!(lower_is_open);
    assert_eq!(focused(&app), vec![ControlId::new("opener", 0)]);
    assert!(!describes(&app, "to menu"));
}

#[test]
fn a_press_on_the_lower_overlay_closes_the_one_opened_from_inside_it_alone_and_presses_nothing() {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    click(&mut app, 30, PANEL_X, SHUT_LOWER_Y);

    assert_eq!(
        logged(&app),
        "Pressed(\"open lower\"), Pressed(\"open upper\"), Pressed(\"shut upper\")"
    );
    assert!(describes(&app, "to menu"));
}

#[test]
fn an_overlay_opened_from_inside_another_takes_presses_and_leaves_the_rest_its_hit_kinds() {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    click(&mut app, 30, UPPER_BUTTON_X, 10.0);

    assert_eq!(
        logged(&app),
        "Pressed(\"open lower\"), Pressed(\"open upper\"), Pressed(\"in upper\")"
    );
    assert_eq!(
        app.hit_kind(Point::new(UPPER_BUTTON_X, 10.0)),
        HitKind::Control
    );
    assert_eq!(
        app.hit_kind(Point::new(PANEL_X, TO_MENU_Y)),
        HitKind::Control
    );
}

#[test]
fn an_overlay_goes_with_the_overlay_it_was_opened_from_inside_and_does_not_open_again() {
    let mut app = started_with_window_focus(page);
    click(&mut app, 10, OPENER_X, 10.0);
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    press_key(&mut app, 30, tab());
    let in_the_upper = focused(&app);
    press_key(&mut app, 40, letter("n"));
    for millis in [50, 60, 70] {
        app.draw_frame(frame_at(millis));
    }

    assert_eq!(in_the_upper, vec![ControlId::new("in upper", 0)]);
    assert!(!describes(&app, "to menu"));
    assert!(!describes(&app, "in upper"));
    assert_eq!(focused(&app), vec![ControlId::new("opener", 0)]);
    assert_eq!(
        mouse_at(&mut app, 80, PointerPhase::Down, UPPER_BUTTON_X, 10.0),
        EventOutcome::Ignored
    );
}

#[test]
fn an_overlay_opened_twice_from_inside_another_gives_the_focus_to_the_control_it_came_from_each_time()
 {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    press_key(&mut app, 30, tab());
    press_key(&mut app, 40, Key::Named(NamedKey::Escape));
    let once_closed_first = focused(&app);
    press_key(&mut app, 50, tab());
    click(&mut app, 60, PANEL_X, TO_UPPER_Y);
    press_key(&mut app, 70, tab());
    let in_the_upper_again = focused(&app);
    press_key(&mut app, 80, Key::Named(NamedKey::Escape));

    assert_eq!(once_closed_first, vec![ControlId::new("to upper", 0)]);
    assert_eq!(in_the_upper_again, vec![ControlId::new("in upper", 0)]);
    assert_eq!(focused(&app), vec![ControlId::new("shut", 0)]);
}

#[test]
fn an_overlay_the_page_left_open_shows_again_when_the_overlay_around_it_opens_again() {
    let mut app = started_with_the_lower_overlay_open();
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    press_key(&mut app, 30, letter("n"));
    let once_shut = describes(&app, "in upper");
    press_key(&mut app, 40, letter("n"));

    assert!(!once_shut);
    assert!(describes(&app, "in upper"));
}

#[test]
fn an_overlay_focused_as_it_opens_keeps_the_keys_from_the_page_under_one_opened_from_inside_it() {
    let mut app = started_with_window_focus(page_with_a_lower_overlay_focused_as_it_opens);
    click(&mut app, 10, OPENER_X, 10.0);
    let as_it_opened = focused(&app);
    click(&mut app, 20, PANEL_X, TO_UPPER_Y);
    let upper_opened = describes(&app, "in upper");
    let outcome = press_key(&mut app, 30, letter("n"));

    assert_eq!(as_it_opened, vec![ControlId::new("first focused", 0)]);
    assert!(upper_opened);
    assert_eq!(outcome, EventOutcome::Handled);
    assert!(describes(&app, "in upper"));
}
