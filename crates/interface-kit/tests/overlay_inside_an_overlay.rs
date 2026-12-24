use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{App, EventOutcome, HitKind, HostTime, Key, NamedKey, PointerPhase};
use interface_kit::{
    ControlId, DescribesControls, DrawContext, KitApp, Leaf, MenuContent, MenuEvents, MenuFrom,
    MenuItem, MenuShown, OverlayOfViews, Placing, Role, Style, View, button, column, leaf, menu,
};
use reactive_values::Reactive;

use crate::support::{NoProps, WHOLE_AREA, click, mouse_at};
use crate::view_tree::frame_at;
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, focused, letter, log_view, logged, press_key,
    started_with_window_focus, tab,
};

const PANEL_X: f32 = 110.0;
const OPENER_X: f32 = 10.0;
const TO_MENU_Y: f32 = 10.0;
const TO_UPPER_Y: f32 = 30.0;
const SHUT_LOWER_Y: f32 = 50.0;
const UPPER_BUTTON_X: f32 = 210.0;

struct NeverStillOnceClosed {
    closed: Cell<bool>,
}

impl Leaf<Logged> for NeverStillOnceClosed {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn close(&self, _: HostTime) {
        self.closed.set(true);
    }

    fn is_still(&self) -> bool {
        !self.closed.get()
    }
}

fn slow_to_go() -> View<Logged> {
    leaf(
        "slow",
        NeverStillOnceClosed {
            closed: Cell::new(false),
        },
    )
}

fn is_open(log: &Log, opened: &'static str, closed: &'static str) -> bool {
    log.holds(&Logged::Pressed(opened)) && !log.holds(&Logged::Pressed(closed))
}

fn described_button(name: &'static str, pressed: &'static str) -> View<Logged> {
    button(name)
        .named(name)
        .style(BUTTON)
        .hit_kind(HitKind::Control)
        .describe(Role::Button, name)
        .on_press(Logged::Pressed(pressed))
}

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
                by_key: false,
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
        column((described_button("in upper", "in upper"),)).style(placed_at(200.0)),
        slow_to_go(),
    ))
    .style(WHOLE_AREA)
}

fn lower_overlay(values: Values) -> View<Logged> {
    column((
        column((
            described_button("to menu", "open menu").overlay(
                values.log.map(|log| is_open(log, "open menu", "shut menu")),
                "menu overlay",
                NoProps,
                one_item_menu,
            ),
            described_button("to upper", "open upper").overlay_of_views(
                values
                    .log
                    .map(|log| is_open(log, "open upper", "shut upper")),
                "upper overlay",
                NoProps,
                OverlayOfViews {
                    set_up: upper_overlay,
                    close: Logged::Pressed("shut upper"),
                },
            ),
            described_button("shut", "shut lower"),
        ))
        .style(placed_at(100.0)),
        slow_to_go(),
    ))
    .style(WHOLE_AREA)
}

fn page(values: &Values) -> View<Logged> {
    column((
        described_button("opener", "open lower").overlay_of_views(
            values
                .log
                .map(|log| is_open(log, "open lower", "shut lower") && !log.holds(&Logged::App)),
            "lower overlay",
            *values,
            OverlayOfViews {
                set_up: lower_overlay,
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
