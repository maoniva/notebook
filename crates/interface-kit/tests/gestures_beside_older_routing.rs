use geometry::{Point, Size, Vector};
use host_contract::{
    App, HitKind, HostEventKind, PointerPhase, ScrollAxis, ScrollBar, ScrollerName,
};
use interface_kit::{
    Animated, DragAxis, DragDirection, FingerRestForMenu, Gesture, Goal, Motion, Placing,
    ScrollViewOptions, SliderAmounts, SliderEvents, Style, TextLook, Theme, View, animated, column,
    scroll_view, slider, text,
};
use reactive_values::Reactive;

use crate::bar_views::{TestApp, presses_drawn};
use crate::support::{finger_event_of, mouse_at, showing_platform_menus};
use crate::view_tree::{Action, Values, at, frame_at, presses, sized, started_app, started_app_on};

const SIZE: Size = Size::new(200.0, 200.0);
const HUNDRED: SliderAmounts = SliderAmounts {
    least: 0,
    most: 100,
    step: 1,
    default: 0,
};

const fn placed(x: f32, y: f32, width: f32, height: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..sized(width, height)
    }
}

fn started(root: fn(&Values) -> View<Action>) -> TestApp {
    let mut app = started_app(root, SIZE, 1.0);
    app.draw_frame(frame_at(1));
    app
}

fn finger(app: &mut TestApp, id: u64, millis: u64, phase: PointerPhase, at_point: Point) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(finger_event_of(id, phase, at_point.x, at_point.y)),
    ));
}

fn winner(app: &TestApp) -> Option<String> {
    app.last_touch()?.winner
}

fn slider_sending_inner(shown: i64) -> View<Action> {
    slider(
        "slider",
        "Amount",
        Reactive::new("amount", shown),
        HUNDRED,
        SliderEvents {
            words: |amount| amount.to_string(),
            changed: |_| Action::PressedInner,
        },
    )
}

fn dragged_sideways(content: View<Action>) -> View<Action> {
    column((content,)).named("outer").gesture(Gesture::drag(
        &[DragDirection::Left, DragDirection::Right],
        |_| Action::PressedOuter,
    ))
}

fn slider_in_a_dragged_view(values: &Values) -> View<Action> {
    column((
        dragged_sideways(slider_sending_inner(50)).style(sized(200.0, 40.0)),
        presses(values),
    ))
}

#[test]
fn a_slider_keeps_its_sideways_drag_from_a_view_around_it_that_declares_one() {
    let mut app = started(slider_in_a_dragged_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(100.0, 10.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(130.0, 10.0));
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(130.0, 10.0));

    assert_eq!(winner(&app).as_deref(), Some("slider drag"));
    let sent = presses_drawn(&mut app, 40);
    assert!(sent.contains(&Action::PressedInner));
    assert!(!sent.contains(&Action::PressedOuter));
}

fn slider_in_a_view_that_takes_everything(values: &Values) -> View<Action> {
    column((
        column((slider_sending_inner(50),))
            .named("outer")
            .style(sized(200.0, 40.0))
            .gesture(Gesture::everything(|_| Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn a_view_that_takes_everything_leaves_the_slider_in_it_no_press() {
    let mut app = started(slider_in_a_view_that_takes_everything);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(100.0, 10.0));
    finger(&mut app, 1, 20, PointerPhase::Up, Point::new(100.0, 10.0));

    assert_eq!(
        presses_drawn(&mut app, 30),
        [Action::PressedOuter, Action::PressedOuter]
    );
}

fn tap_beside_a_slider(values: &Values) -> View<Action> {
    column((
        column(())
            .named("tapped")
            .style(sized(200.0, 40.0))
            .gesture(Gesture::tap(Action::PressedOuter)),
        slider_sending_inner(50),
        presses(values),
    ))
}

#[test]
fn a_tap_of_one_finger_leaves_the_slider_another_finger_drags() {
    let mut app = started(tap_beside_a_slider);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(100.0, 50.0));
    finger(&mut app, 2, 30, PointerPhase::Move, Point::new(130.0, 50.0));
    finger(&mut app, 1, 40, PointerPhase::Up, Point::new(20.0, 20.0));
    let before = presses_drawn(&mut app, 50);
    finger(&mut app, 2, 60, PointerPhase::Move, Point::new(160.0, 50.0));

    assert_eq!(presses_drawn(&mut app, 70).len(), before.len() + 1);
}

fn scrolled_page() -> View<Action> {
    scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("page"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Hidden,
            line_length: 10.0,
        },
        text(TextLook::WORDS, "Line").style(sized(200.0, 900.0)),
    )
    .named("page")
    .style(sized(200.0, 160.0))
}

fn tap_beside_a_scroller(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(200.0, 40.0))
            .gesture(Gesture::tap(Action::PressedOuter)),
        scrolled_page(),
        presses(values),
    ))
}

fn scrolled_by(app: &mut TestApp, millis: u64) -> Vec<Vector> {
    let frame = app.draw_frame(frame_at(millis));
    let mut offsets = Vec::new();
    crate::support::gather_group_offsets(&frame.display_list, &mut offsets);
    offsets.retain(|offset| offset.y < 0.0);
    offsets
}

#[test]
fn a_tap_of_one_finger_leaves_the_page_another_finger_scrolls() {
    let mut app = started(tap_beside_a_scroller);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 150.0));
    finger(&mut app, 2, 30, PointerPhase::Move, Point::new(20.0, 130.0));
    finger(&mut app, 1, 40, PointerPhase::Up, Point::new(20.0, 20.0));
    finger(&mut app, 2, 50, PointerPhase::Move, Point::new(20.0, 100.0));

    assert_eq!(scrolled_by(&mut app, 60), [Vector::new(0.0, -50.0)]);
}

fn menu_button_in_a_held_view(values: &Values) -> View<Action> {
    column((
        column((column(())
            .named("menu button")
            .style(sized(100.0, 40.0))
            .on_press_or_finger_release(Action::PressedInner)
            .opens_menu_under_a_resting_finger(FingerRestForMenu::OnAScrolledButton),))
        .named("held")
        .gesture(Gesture::hold(Action::PressedOuter))
        .gesture(Gesture::tap(Action::PressedOuter)),
        presses(values),
    ))
}

fn with_a_finger_resting_on_a_menu_button() -> TestApp {
    let mut app = started_app_on(menu_button_in_a_held_view, showing_platform_menus(SIZE));
    app.draw_frame(frame_at(1));
    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    app
}

#[test]
fn a_rest_that_opened_a_button_s_menu_is_no_hold_of_the_view_around_it() {
    let mut app = with_a_finger_resting_on_a_menu_button();

    app.handle_event(at(310, HostEventKind::Wake));
    assert_eq!(winner(&app).as_deref(), Some("menu button hold"));
    app.handle_event(at(510, HostEventKind::Wake));

    assert_eq!(presses_drawn(&mut app, 520), [Action::PressedInner]);
}

#[test]
fn a_rest_the_app_is_told_of_late_goes_to_the_gesture_whose_time_passed_first() {
    let mut app = with_a_finger_resting_on_a_menu_button();

    app.handle_event(at(900, HostEventKind::Wake));

    assert_eq!(winner(&app).as_deref(), Some("menu button hold"));
    assert_eq!(presses_drawn(&mut app, 910), [Action::PressedInner]);
}

fn dragged_view_around_a_scroller(values: &Values) -> View<Action> {
    column((dragged_sideways(scrolled_page()), presses(values)))
}

#[test]
fn a_mouse_press_on_a_scroller_goes_to_the_gesture_declared_around_it() {
    let mut app = started(dragged_view_around_a_scroller);

    mouse_at(&mut app, 10, PointerPhase::Down, 20.0, 20.0);
    mouse_at(&mut app, 20, PointerPhase::Move, 60.0, 20.0);

    assert_eq!(presses_drawn(&mut app, 30), [Action::PressedOuter]);
}

fn older_button_in_a_tapped_view(values: &Values) -> View<Action> {
    column((
        column((column(())
            .named("button")
            .style(sized(100.0, 20.0))
            .on_release(Action::PressedInner),))
        .named("card")
        .style(sized(100.0, 60.0))
        .gesture(Gesture::hold(Action::PressedOuter)),
        presses(values),
    ))
}

#[test]
fn a_button_the_finger_lifts_beside_wins_nothing() {
    let mut app = started(older_button_in_a_tapped_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 15.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(20.0, 24.0));
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(20.0, 24.0));

    assert_eq!(winner(&app), None);
    assert_eq!(presses_drawn(&mut app, 40), []);
}

fn handle_place() -> Animated {
    let goal = Goal {
        place: 0.0,
        motion: Motion::Spring(Theme::LIGHT.panel_spring),
    };
    animated("handle place", Reactive::new("handle goal", goal), 0.1)
}

fn older_handle_in_a_dragged_view(values: &Values) -> View<Action> {
    column((
        dragged_sideways(column(()).style(sized(100.0, 40.0)).drag(
            handle_place(),
            DragAxis::X,
            |_| Action::PressedInner,
        )),
        presses(values),
    ))
}

#[test]
fn a_handle_of_the_older_routing_keeps_its_drag_from_a_view_around_it() {
    let mut app = started(older_handle_in_a_dragged_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(60.0, 20.0));
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(60.0, 20.0));

    assert_eq!(presses_drawn(&mut app, 40), [Action::PressedInner]);
}

fn toolbar_over_a_page(values: &Values) -> View<Action> {
    column((
        scrolled_page(),
        column((column(())
            .named("bold")
            .style(sized(40.0, 40.0))
            .gesture(Gesture::tap(Action::PressedInner)),))
        .hit_kind(HitKind::Toolbar)
        .hit_kind_throughout(HitKind::Toolbar)
        .style(placed(0.0, 40.0, 200.0, 40.0)),
        presses(values),
    ))
}

#[test]
fn a_finger_that_goes_up_from_the_toolbar_does_not_scroll_the_page_under_it() {
    let mut app = started(toolbar_over_a_page);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 60.0));
    finger(&mut app, 1, 20, PointerPhase::Move, Point::new(20.0, 20.0));
    assert_eq!(scrolled_by(&mut app, 30), []);
    finger(&mut app, 1, 40, PointerPhase::Up, Point::new(20.0, 20.0));

    finger(&mut app, 1, 50, PointerPhase::Down, Point::new(20.0, 150.0));
    finger(&mut app, 1, 60, PointerPhase::Move, Point::new(20.0, 110.0));
    assert_eq!(scrolled_by(&mut app, 70), [Vector::new(0.0, -40.0)]);
}

#[test]
fn the_last_touch_is_that_of_the_finger_that_went_down_last() {
    let mut app = started(older_button_in_a_tapped_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 50.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 150.0));
    assert_eq!(app.last_touch(), None);
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(20.0, 50.0));

    assert_eq!(app.last_touch(), None);
}

fn followed_view_around_a_tapped_one(values: &Values) -> View<Action> {
    column((
        column((column(())
            .style(sized(100.0, 40.0))
            .gesture(Gesture::tap(Action::PressedOuter)),))
        .on_pointer(|pointer, _| match pointer.phase {
            PointerPhase::Leave => Action::PressedInner,
            _ => Action::Widen,
        }),
        presses(values),
    ))
}

#[test]
fn a_mouse_that_leaves_the_window_while_pressed_is_no_longer_over_a_view_around_the_press() {
    let mut app = started(followed_view_around_a_tapped_one);

    mouse_at(&mut app, 10, PointerPhase::Move, 20.0, 20.0);
    mouse_at(&mut app, 20, PointerPhase::Down, 20.0, 20.0);
    mouse_at(&mut app, 30, PointerPhase::Leave, -5.0, 20.0);
    mouse_at(&mut app, 40, PointerPhase::Up, -5.0, 20.0);

    assert_eq!(
        presses_drawn(&mut app, 50),
        [Action::Widen, Action::PressedInner]
    );
}

fn button_enabled_while(enabled: impl interface_kit::Property<bool>) -> View<Action> {
    column((column(())
        .named("button")
        .style(sized(100.0, 20.0))
        .on_release(Action::PressedInner)
        .enabled_from(enabled),))
    .named("card")
    .style(sized(100.0, 60.0))
    .gesture(Gesture::tap(Action::PressedOuter))
}

fn disabled_button_in_a_tapped_view(values: &Values) -> View<Action> {
    column((
        button_enabled_while(Reactive::new("enabled", false)),
        presses(values),
    ))
}

#[test]
fn a_tap_on_a_disabled_button_is_not_one_on_the_view_around_it() {
    let mut app = started(disabled_button_in_a_tapped_view);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 10.0));
    finger(&mut app, 1, 30, PointerPhase::Up, Point::new(20.0, 10.0));

    assert_eq!(winner(&app).as_deref(), Some("button press"));
    assert_eq!(presses_drawn(&mut app, 40), []);
}

fn button_that_another_disables(values: &Values) -> View<Action> {
    column((
        button_enabled_while(values.inner_shown),
        column(())
            .style(placed(0.0, 100.0, 100.0, 40.0))
            .gesture(Gesture::tap(Action::HideInner)),
        presses(values),
    ))
}

#[test]
fn a_tap_on_a_button_disabled_while_the_finger_is_down_is_not_one_on_the_view_around_it() {
    let mut app = started(button_that_another_disables);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 10.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 120.0));
    finger(&mut app, 2, 30, PointerPhase::Up, Point::new(20.0, 120.0));
    finger(&mut app, 1, 40, PointerPhase::Up, Point::new(20.0, 10.0));

    assert_eq!(presses_drawn(&mut app, 50), [Action::HideInner]);
}

#[test]
fn a_finger_beside_the_page_does_not_scroll_it_while_another_holds_it() {
    let mut app = started(tap_beside_a_scroller);

    finger(&mut app, 1, 10, PointerPhase::Down, Point::new(20.0, 20.0));
    finger(&mut app, 2, 20, PointerPhase::Down, Point::new(20.0, 150.0));
    finger(&mut app, 1, 30, PointerPhase::Move, Point::new(20.0, 21.0));

    assert_eq!(scrolled_by(&mut app, 40), []);
}

#[test]
fn a_scroller_may_take_a_finger_beside_the_toolbar_and_not_from_it() {
    let app = started(toolbar_over_a_page);
    let page = ScrollerName("page");

    assert!(!app.scroller_may_take_finger(Point::new(20.0, 60.0), page));
    assert!(!app.scroller_may_take_finger(Point::new(150.0, 60.0), page));
    assert!(app.scroller_may_take_finger(Point::new(20.0, 100.0), page));
}
