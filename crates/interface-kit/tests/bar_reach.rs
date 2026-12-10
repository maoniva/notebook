use geometry::{Point, Scaling, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, HostRequest, HostState, HostTime, NamedKey,
    PointerButton, PointerEvent, PointerPhase, ScrollPhase, Scrolling,
};
use interface_kit::{
    BarSegment, CoastTimes, ControlState, DescribesControls, DragAxis, Goal, GroupNumbers, Motion,
    Placing, Role, Style, Theme, View, animated, bar, bar_segmented_control, column,
};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_segments::{SEGMENTS, segment_button};
use crate::bar_views::{
    TestApp, fills_in, finger, four_buttons_with_a_divider_among_them, presses_drawn,
};
use crate::bar_views_scrolled::{
    NARROW_BAR, column_whose_press_hides_inner, narrow_bar_of, scroll_sideways,
};
use crate::support::{finger_event_of, key, mouse, outlines_of_focus_rings};
use crate::view_tree::{
    Action, Values, at, frame_at, pointer_at, presses, rect, sized, started_app, started_app_on,
    state,
};

const SIZE: Size = Size::new(400.0, 200.0);

fn whole_bar() -> View<Action> {
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        four_buttons_with_a_divider_among_them(),
    )
}

fn narrow_bar() -> View<Action> {
    narrow_bar_of(120.0, None)
}

fn toolbar_kind_bar(_: &Values) -> View<Action> {
    whole_bar().hit_kind_throughout(HitKind::Toolbar)
}

fn control_kind_bar(_: &Values) -> View<Action> {
    whole_bar()
}

#[test]
fn a_bar_its_buttons_and_the_room_between_them_answer_the_hit_kind_given_throughout() {
    let mut toolbar = started_app(toolbar_kind_bar, SIZE, 1.0);
    toolbar.draw_frame(frame_at(0));
    let mut control = started_app(control_kind_bar, SIZE, 1.0);
    control.draw_frame(frame_at(0));
    let on_a_button = Point::new(115.0, 60.0);
    let in_a_gap = Point::new(104.0, 60.0);
    let outside = Point::new(90.0, 60.0);

    assert_eq!(toolbar.hit_kind(on_a_button), HitKind::Toolbar);
    assert_eq!(toolbar.hit_kind(in_a_gap), HitKind::Toolbar);
    assert_eq!(toolbar.hit_kind(outside), HitKind::Background);
    assert_eq!(control.hit_kind(on_a_button), HitKind::Control);
    assert_eq!(control.hit_kind(in_a_gap), HitKind::Control);
}

fn grouped_bar_between_buttons(_: &Values) -> View<Action> {
    let button = |name: &'static str| {
        column(())
            .named(name)
            .style(sized(50.0, 20.0))
            .describe(Role::Button, name)
            .on_press(Action::PressedOuter)
    };
    column((
        button("before"),
        whole_bar()
            .named("grouped bar")
            .describe(Role::Group, "Toolbar"),
        button("after"),
    ))
}

fn described(app: &TestApp) -> Vec<(Role, String, Option<&'static str>)> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .map(|control| {
            (
                control.role,
                control.label.clone(),
                control.parent.map(|parent| parent.control),
            )
        })
        .collect()
}

fn focused_label(app: &TestApp) -> String {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .unwrap_or_default()
}

#[test]
fn a_described_bar_is_a_group_that_holds_its_buttons_and_tab_stops_at_it_once() {
    let mut app = started_app(grouped_bar_between_buttons, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    let in_bar = |label: &str| (Role::Button, label.to_owned(), Some("grouped bar"));

    assert_eq!(
        described(&app),
        vec![
            (Role::Button, "before".to_owned(), None),
            (Role::Group, "Toolbar".to_owned(), None),
            in_bar("B"),
            in_bar("I"),
            in_bar("U"),
            in_bar("Clear"),
            (Role::Button, "after".to_owned(), None),
        ]
    );

    let mut stops = Vec::new();
    for millis in [10, 20, 30] {
        key(&mut app, millis, NamedKey::Tab);
        stops.push(focused_label(&app));
    }
    assert_eq!(stops, ["before", "Toolbar", "after"]);
}

fn grouped_segments(_: &Values) -> View<Action> {
    let segments = SEGMENTS
        .iter()
        .zip(["large segment", "small segment", "body segment"])
        .map(|((label, text), name)| BarSegment {
            name,
            content: segment_button(label, text),
            action: Action::PressedInner,
        })
        .collect();
    let chosen = Reactive::new("chosen segment", Some(0));
    bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        vec![bar_segmented_control(Theme::LIGHT, chosen, 0, segments)],
    )
    .named("grouped bar")
    .describe(Role::Group, "Toolbar")
}

#[test]
fn a_group_s_segments_are_described_inside_it_and_tab_stops_at_the_group_alone() {
    let mut app = started_app(grouped_segments, SIZE, 1.0);
    app.draw_frame(frame_at(0));

    let segment = |label: &str| (Role::Segment, label.to_owned(), Some("grouped bar"));
    assert_eq!(
        described(&app),
        vec![
            (Role::Group, "Toolbar".to_owned(), None),
            segment("Large Heading"),
            segment("Small Heading"),
            segment("Body"),
        ]
    );
    for millis in [10, 20] {
        key(&mut app, millis, NamedKey::Tab);
        assert_eq!(focused_label(&app), "Toolbar");
    }
}

fn hidden_bar_over_a_pressed_view(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(400.0, 200.0))
            .on_press(Action::Widen),
        narrow_bar()
            .hit_kind_throughout(HitKind::Toolbar)
            .out_of_reach_while(true),
        presses(values),
    ))
}

#[test]
fn a_hidden_bar_takes_no_press_or_hover_and_is_described_not_at_all_though_it_is_drawn() {
    let mut app = started_app(hidden_bar_over_a_pressed_view, SIZE, 1.0);
    let first = app.draw_frame(frame_at(0));
    pointer_at(&mut app, 10, PointerPhase::Move, 115.0, 68.0);
    let hovered = app.draw_frame(frame_at(20));

    assert_eq!(
        fills_in(&first, Theme::LIGHT.row_fill),
        vec![rect(100.0, 50.0, 120.0, 36.0)]
    );
    assert_eq!(fills_in(&hovered, Theme::LIGHT.hovered_fill), Vec::new());
    assert_eq!(app.hit_kind(Point::new(115.0, 68.0)), HitKind::Background);
    assert_eq!(described(&app), Vec::new());

    pointer_at(&mut app, 30, PointerPhase::Down, 115.0, 68.0);
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 68.0);
    assert_eq!(presses_drawn(&mut app, 50), vec![Action::Widen]);
    finger(
        &mut app,
        60,
        finger_event_of(1, PointerPhase::Down, 115.0, 80.0),
    );
    finger(
        &mut app,
        70,
        finger_event_of(1, PointerPhase::Up, 115.0, 80.0),
    );
    assert_eq!(
        presses_drawn(&mut app, 80),
        vec![Action::Widen, Action::Widen]
    );
}

#[test]
fn a_hidden_bar_takes_no_scroll() {
    let mut app = started_app(hidden_bar_over_a_pressed_view, SIZE, 1.0);
    app.draw_frame(frame_at(0));

    let outcome = scroll_sideways(&mut app, 10, ScrollPhase::Wheel, 20.0);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(
        fills_in(&frame, Theme::LIGHT.on_fill),
        vec![rect(133.0, 55.0, 26.0, 26.0)]
    );
}

fn narrow_bar_a_press_hides(values: &Values) -> View<Action> {
    let shown = values.inner_shown;
    let hidden = derived("bar hidden", move || !shown.get());
    column((
        column_whose_press_hides_inner(),
        narrow_bar().out_of_reach_while(hidden),
        presses(values),
    ))
}

fn press_the_button_outside(app: &mut TestApp, millis: u64) {
    pointer_at(app, millis, PointerPhase::Down, 10.0, 10.0);
    pointer_at(app, millis + 1, PointerPhase::Up, 10.0, 10.0);
}

fn on_a_host_with_scrollers() -> HostState {
    let mut host_state = state(SIZE, 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    host_state
}

fn requests_of(app: &mut TestApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests
}

#[test]
fn hiding_a_bar_removes_its_scroller() {
    let mut app = started_app_on(narrow_bar_a_press_hides, on_a_host_with_scrollers());
    app.draw_frame(frame_at(0));
    requests_of(&mut app);

    press_the_button_outside(&mut app, 10);
    app.draw_frame(frame_at(20));

    assert!(requests_of(&mut app).contains(&HostRequest::RemoveScroller(NARROW_BAR)));
}

fn wakes_asked_for_after_a_flick(
    root: fn(&Values) -> View<Action>,
    then: fn(&mut TestApp),
) -> bool {
    let mut app = started_app(root, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    scroll_sideways(&mut app, 10, ScrollPhase::FingerStart, 0.0);
    scroll_sideways(&mut app, 40, ScrollPhase::FingerMove, 2.0);
    scroll_sideways(&mut app, 70, ScrollPhase::FingerMove, 2.0);
    scroll_sideways(&mut app, 75, ScrollPhase::FingerEnd, 0.0);
    then(&mut app);
    (8..300).any(|refresh| {
        app.draw_frame(frame_at(refresh * 10));
        requests_of(&mut app)
            .iter()
            .any(|request| matches!(request, HostRequest::WakeAt(HostTime(_))))
    })
}

#[test]
fn a_hidden_bar_s_momentum_asks_for_no_wake() {
    assert!(wakes_asked_for_after_a_flick(
        narrow_bar_a_press_hides,
        |_| {}
    ));
    assert!(!wakes_asked_for_after_a_flick(
        narrow_bar_a_press_hides,
        |app| press_the_button_outside(app, 76)
    ));
}

fn bar_its_clear_button_hides(values: &Values) -> View<Action> {
    let shown = values.inner_shown;
    let hidden = derived("bar hidden", move || !shown.get());
    column((whole_bar().out_of_reach_while(hidden), presses(values)))
}

#[test]
fn hiding_a_bar_unhovers_the_button_the_mouse_is_over() {
    let mut app = started_app(bar_its_clear_button_hides, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    pointer_at(&mut app, 10, PointerPhase::Move, 210.0, 68.0);
    let hovered = app.draw_frame(frame_at(20));
    pointer_at(&mut app, 30, PointerPhase::Down, 210.0, 68.0);
    pointer_at(&mut app, 40, PointerPhase::Up, 210.0, 68.0);
    let hidden = app.draw_frame(frame_at(50));

    assert_eq!(fills_in(&hovered, Theme::LIGHT.hovered_fill).len(), 1);
    assert_eq!(fills_in(&hidden, Theme::LIGHT.hovered_fill), Vec::new());
}

#[test]
fn hiding_a_bar_lets_go_of_the_press_held_on_it_and_shows_no_focus_on_it() {
    let mut app = started_app(bar_its_clear_button_hides, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    for millis in [10, 11, 12, 13] {
        key(&mut app, millis, NamedKey::Tab);
    }
    pointer_at(&mut app, 20, PointerPhase::Down, 115.0, 68.0);
    let held = app.draw_frame(frame_at(25));
    key(&mut app, 30, NamedKey::Enter);
    let hidden = app.draw_frame(frame_at(40));
    pointer_at(&mut app, 50, PointerPhase::Up, 115.0, 68.0);

    assert_eq!(fills_in(&held, Theme::LIGHT.held_fill).len(), 1);
    assert_eq!(fills_in(&hidden, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(outlines_of_focus_rings(&hidden), Vec::new());
    key(&mut app, 60, NamedKey::Enter);
    assert_eq!(presses_drawn(&mut app, 70), vec![Action::HideInner]);
}

fn bar_shown_by_a_press(values: &Values) -> View<Action> {
    column((
        column_whose_press_hides_inner(),
        narrow_bar().out_of_reach_while(values.inner_shown),
        presses(values),
    ))
}

#[test]
fn a_bar_shown_again_takes_presses_and_scrolls_and_has_its_scroller() {
    let mut app = started_app_on(bar_shown_by_a_press, on_a_host_with_scrollers());
    app.draw_frame(frame_at(0));
    let hidden = requests_of(&mut app);
    press_the_button_outside(&mut app, 10);
    app.draw_frame(frame_at(20));
    let shown = requests_of(&mut app);
    let sets_scroller = |requests: &[HostRequest]| {
        requests.iter().any(|request| {
            matches!(request, HostRequest::SetScroller(scroller) if scroller.name == NARROW_BAR)
        })
    };

    assert!(!sets_scroller(&hidden));
    assert!(sets_scroller(&shown));
    pointer_at(&mut app, 30, PointerPhase::Down, 115.0, 68.0);
    pointer_at(&mut app, 40, PointerPhase::Up, 115.0, 68.0);
    assert_eq!(
        presses_drawn(&mut app, 50),
        vec![Action::HideInner, Action::PressedOuter]
    );
}

fn growing_bar(values: &Values) -> View<Action> {
    column((
        column((whole_bar(),))
            .group_numbers_from(0_u8, |_| GroupNumbers {
                scaling: Scaling::new(Point::new(100.0, 50.0), 0.25),
                opacity: 128,
                ..GroupNumbers::NONE
            })
            .style(sized(400.0, 200.0)),
        presses(values),
    ))
}

#[test]
fn a_bar_drawn_small_while_it_grows_takes_a_press_where_it_will_be_whole() {
    let mut app = started_app(growing_bar, SIZE, 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 210.0, 68.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 210.0, 68.0);

    assert_eq!(presses_drawn(&mut app, 30), vec![Action::HideInner]);
}

const OVER_EVERYTHING: Style = Style {
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..sized(400.0, 200.0)
};

fn pressed_view_under(over: View<Action>, values: &Values) -> View<Action> {
    column((
        column(())
            .style(OVER_EVERYTHING)
            .on_press(Action::Widen)
            .on_secondary_press(|_| Action::Widen),
        column((over.style(OVER_EVERYTHING),))
            .style(OVER_EVERYTHING)
            .out_of_reach_while(true),
        presses(values),
    ))
}

fn view_under_a_hidden_drag_handle(values: &Values) -> View<Action> {
    let still = Goal {
        place: 0.0,
        motion: Motion::Coast(CoastTimes {
            time_constant_millis: 300,
        }),
    };
    let dragged = animated("dragged", Reactive::new("dragged goal", still), 0.1);
    pressed_view_under(
        column(()).drag(dragged, DragAxis::X, |_| Action::PressedInner),
        values,
    )
}

#[test]
fn a_hidden_drag_handle_leaves_its_press_to_the_view_under_it() {
    let mut app = started_app(view_under_a_hidden_drag_handle, SIZE, 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 50.0, 50.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 50.0, 50.0);

    assert_eq!(presses_drawn(&mut app, 30), vec![Action::Widen]);
}

fn view_under_a_hidden_opener_of_a_menu(values: &Values) -> View<Action> {
    pressed_view_under(
        column(()).on_secondary_press(|_| Action::PressedInner),
        values,
    )
}

#[test]
fn a_hidden_view_leaves_a_secondary_press_to_the_view_under_it() {
    let mut app = started_app(view_under_a_hidden_opener_of_a_menu, SIZE, 1.0);
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(PointerEvent {
            button: Some(PointerButton::Secondary),
            ..mouse(PointerPhase::Down, 50.0, 50.0)
        }),
    ));

    assert_eq!(presses_drawn(&mut app, 20), vec![Action::Widen]);
}

fn button_outside_and_a_bar_its_clear_button_hides(values: &Values) -> View<Action> {
    column((
        column(())
            .named("outside")
            .style(sized(50.0, 20.0))
            .describe(Role::Button, "Outside"),
        bar_its_clear_button_hides(values),
    ))
}

#[test]
fn tab_from_a_button_whose_bar_is_hidden_goes_to_a_button_outside_it() {
    let mut app = started_app(button_outside_and_a_bar_its_clear_button_hides, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    for millis in [10, 11, 12, 13, 14] {
        key(&mut app, millis, NamedKey::Tab);
    }
    assert_eq!(focused_label(&app), "Clear");
    key(&mut app, 20, NamedKey::Enter);

    key(&mut app, 30, NamedKey::Tab);

    assert_eq!(focused_label(&app), "Outside");
}

fn toolbar_kind_narrow_bar(_: &Values) -> View<Action> {
    narrow_bar().hit_kind_throughout(HitKind::Toolbar)
}

#[test]
fn a_scrolled_bar_answers_the_hit_kind_given_throughout_wherever_it_shows() {
    let mut app = started_app(toolbar_kind_narrow_bar, SIZE, 1.0);
    app.draw_frame(frame_at(0));
    scroll_sideways(&mut app, 10, ScrollPhase::Wheel, 20.0);
    app.draw_frame(frame_at(20));

    for x in [101.0, 120.0, 112.0, 219.0] {
        assert_eq!(app.hit_kind(Point::new(x, 68.0)), HitKind::Toolbar);
    }
    assert_eq!(app.hit_kind(Point::new(230.0, 68.0)), HitKind::Background);
}
