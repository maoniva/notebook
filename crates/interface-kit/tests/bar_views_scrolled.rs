use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size, Vector, pixels_from_f64};
use host_contract::{
    App, HostEventKind, HostRequest, Modifiers, PointerPhase, ScrollAxis, ScrollBar, ScrollDelta,
    ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove, ScrollerName, Scrolling,
};
use interface_kit::{BarScroll, DescribesControls, Property, Theme, View, column, scrolled_bar};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_views::{
    TestApp, drawn, drawn_by_the_old_row, fills_in, finger, four_buttons_with_a_divider_among_them,
    old_row, presses_drawn,
};
use crate::support::finger_event_of;
use crate::view_tree::{
    Action, Values, at, drawn_presses, frame_at, pointer_at, presses, rect, sized, started_app,
    started_app_on, state,
};

const NARROW_BAR: ScrollerName = ScrollerName("narrow bar");

fn narrow_bar_of(width: impl Property<f32>, kept: Option<Reactive<f64>>) -> View<Action> {
    scrolled_bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        BarScroll {
            scroller: NARROW_BAR,
            width,
            offset_kept_in: kept,
        },
        four_buttons_with_a_divider_among_them(),
    )
}

fn narrow_bar(_: &Values) -> View<Action> {
    narrow_bar_of(120.0, None)
}

fn narrow_bar_and_presses(values: &Values) -> View<Action> {
    column((narrow_bar(values), presses(values)))
}

fn wheel_sideways(app: &mut TestApp, millis: u64, pixels: f32) {
    app.handle_event(at(
        millis,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(Vector::new(pixels, 0.0)),
            phase: ScrollPhase::Wheel,
            position: Point::new(150.0, 68.0),
            modifiers: Modifiers::NONE,
        }),
    ));
}

#[test]
fn a_narrow_bar_draws_as_the_old_row_at_the_same_width_and_scroll_offset() {
    let mut app = started_app(narrow_bar, Size::new(400.0, 200.0), 1.0);
    let mut row = old_row();
    row.set_width(Some(120.0));

    assert_eq!(
        drawn(&app.draw_frame(frame_at(0))),
        drawn_by_the_old_row(&row)
    );

    wheel_sideways(&mut app, 10, 20.0);
    row.set_scroll_offset(20.0);
    assert_eq!(
        drawn(&app.draw_frame(frame_at(20))),
        drawn_by_the_old_row(&row)
    );
}

fn finger_at(app: &mut TestApp, millis: u64, phase: PointerPhase, x: f32) {
    finger(app, millis, finger_event_of(1, phase, x, 68.0));
}

#[test]
fn a_finger_s_drag_scrolls_the_bar_and_its_press_lets_go_and_sends_nothing() {
    let mut app = started_app(narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    finger_at(&mut app, 10, PointerPhase::Down, 146.0);
    let pressed = app.draw_frame(frame_at(15));
    finger_at(&mut app, 20, PointerPhase::Move, 126.0);
    let dragged = app.draw_frame(frame_at(25));
    finger_at(&mut app, 400, PointerPhase::Up, 126.0);

    assert_eq!(fills_in(&pressed, Theme::LIGHT.held_fill).len(), 1);
    assert_eq!(fills_in(&dragged, Theme::LIGHT.held_fill), Vec::new());
    assert_eq!(
        fills_in(&dragged, Theme::LIGHT.on_fill),
        vec![rect(113.0, 55.0, 26.0, 26.0)]
    );
    assert_eq!(presses_drawn(&mut app, 410), Vec::new());
}

#[test]
fn a_press_on_a_button_scrolled_into_sight_sends_its_action() {
    let mut app = started_app(narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    wheel_sideways(&mut app, 10, 36.0);
    finger_at(&mut app, 20, PointerPhase::Down, 200.0);
    finger_at(&mut app, 30, PointerPhase::Up, 200.0);

    assert_eq!(presses_drawn(&mut app, 40), vec![Action::HideInner]);
}

#[test]
fn a_held_press_follows_its_button_as_the_bar_scrolls() {
    let pressed_italic_then_scrolled = || {
        let mut app = started_app(narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
        app.draw_frame(frame_at(0));
        pointer_at(&mut app, 10, PointerPhase::Down, 146.0, 68.0);
        wheel_sideways(&mut app, 20, 36.0);
        app
    };

    let mut where_pressed = pressed_italic_then_scrolled();
    pointer_at(&mut where_pressed, 30, PointerPhase::Up, 146.0, 68.0);
    assert_eq!(presses_drawn(&mut where_pressed, 40), Vec::new());

    let mut where_drawn = pressed_italic_then_scrolled();
    pointer_at(&mut where_drawn, 30, PointerPhase::Up, 115.0, 68.0);
    assert_eq!(
        presses_drawn(&mut where_drawn, 40),
        vec![Action::PressedInner]
    );
}

#[test]
fn a_press_let_go_past_the_bar_s_end_sends_nothing_though_its_button_reaches_there_unseen() {
    let mut app = started_app(narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 210.0, 68.0);
    pointer_at(&mut app, 20, PointerPhase::Up, 230.0, 68.0);

    assert_eq!(presses_drawn(&mut app, 30), Vec::new());
}

fn very_narrow_bar(_: &Values) -> View<Action> {
    narrow_bar_of(60.0, None)
}

fn described_places(app: &TestApp) -> Vec<(String, Rect)> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .map(|control| (control.label.clone(), control.rect))
        .collect()
}

#[test]
fn a_button_scrolled_out_is_described_cut_to_the_bar_or_at_its_nearer_end_with_no_width() {
    let mut app = started_app(very_narrow_bar, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    wheel_sideways(&mut app, 10, 40.0);
    app.draw_frame(frame_at(20));

    assert_eq!(
        described_places(&app),
        vec![
            ("B".to_owned(), rect(100.0, 55.0, 0.0, 26.0)),
            ("I".to_owned(), rect(100.0, 55.0, 19.0, 26.0)),
            ("U".to_owned(), rect(130.0, 55.0, 26.0, 26.0)),
            ("Clear".to_owned(), rect(158.0, 55.0, 2.0, 26.0)),
        ]
    );

    wheel_sideways(&mut app, 30, -40.0);
    app.draw_frame(frame_at(40));
    assert_eq!(
        described_places(&app)[2..],
        [
            ("U".to_owned(), rect(160.0, 55.0, 0.0, 26.0)),
            ("Clear".to_owned(), rect(160.0, 55.0, 0.0, 26.0)),
        ]
    );
}

const KEPT_OFFSET: Colour = Colour::opaque(1, 2, 3);

fn mark_at(offset: f64) -> DisplayItem {
    DisplayItem::FillRoundedRect {
        rect: Rect::new(
            Point::new(pixels_from_f64(offset), 0.0),
            Size::new(1.0, 1.0),
        ),
        corner_radius: 0.0,
        colour: KEPT_OFFSET,
    }
}

fn narrow_bar_and_its_kept_offset(_: &Values) -> View<Action> {
    let kept = Reactive::new("kept offset", 0.0);
    column((
        narrow_bar_of(120.0, Some(kept)),
        column(()).draw_from(kept, |offset, _, display_list| {
            display_list.push(mark_at(*offset));
        }),
    ))
}

#[test]
fn the_bar_s_scroll_offset_is_kept_in_the_app_s_value() {
    let mut app = started_app(narrow_bar_and_its_kept_offset, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    wheel_sideways(&mut app, 10, 24.0);

    assert_eq!(
        fills_in(&app.draw_frame(frame_at(20)), KEPT_OFFSET),
        vec![rect(24.0, 0.0, 1.0, 1.0)]
    );
}

#[test]
fn on_a_host_with_scrollers_the_bar_keeps_one_and_a_press_its_scroll_takes_over_sends_nothing() {
    let mut host_state = state(Size::new(400.0, 200.0), 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    let mut app = started_app_on(narrow_bar_and_presses, host_state);
    app.draw_frame(frame_at(0));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    finger_at(&mut app, 10, PointerPhase::Down, 146.0);
    finger_at(&mut app, 20, PointerPhase::Cancel, 136.0);
    app.handle_event(at(
        30,
        HostEventKind::ScrollerMoved {
            scroller: NARROW_BAR,
            scroller_offset: 20.0,
            motion: ScrollerMotion::Dragging,
        },
    ));
    let frame = app.draw_frame(frame_at(40));

    assert!(requests.contains(&HostRequest::SetScroller(Scroller {
        name: NARROW_BAR,
        axis: ScrollAxis::Horizontal,
        region: rect(100.0, 50.0, 120.0, 36.0),
        extent: 156.0,
        scroller_offset: 0.0,
        scroll_bar: ScrollBar::Hidden,
        moved: ScrollerMove::Jump,
    })));
    assert_eq!(
        fills_in(&frame, Theme::LIGHT.on_fill),
        vec![rect(113.0, 55.0, 26.0, 26.0)]
    );
    assert_eq!(drawn_presses(&frame), Vec::new());
}

fn bar_whose_width_a_press_changes(values: &Values) -> View<Action> {
    let narrow = values.inner_shown;
    let width = derived("bar width", move || if narrow.get() { 60.0 } else { 90.0 });
    column((
        narrow_bar_of(width, None),
        column(())
            .style(sized(50.0, 20.0))
            .on_press(Action::HideInner),
    ))
}

#[test]
fn the_bar_is_as_wide_as_its_property_says() {
    let mut app = started_app(
        bar_whose_width_a_press_changes,
        Size::new(400.0, 200.0),
        1.0,
    );
    let before = fills_in(&app.draw_frame(frame_at(0)), Theme::LIGHT.row_fill);
    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let after = fills_in(&app.draw_frame(frame_at(20)), Theme::LIGHT.row_fill);

    assert_eq!(before, vec![rect(100.0, 50.0, 60.0, 36.0)]);
    assert_eq!(after, vec![rect(100.0, 50.0, 90.0, 36.0)]);
}
