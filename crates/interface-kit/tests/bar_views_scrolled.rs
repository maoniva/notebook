use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size, Vector, pixels_from_f64};
use host_contract::{
    App, EventOutcome, HostEventKind, HostRequest, Modifiers, PointerPhase, ScrollAxis, ScrollBar,
    ScrollDelta, ScrollEvent, ScrollPhase, Scroller, ScrollerMotion, ScrollerMove, ScrollerName,
    Scrolling,
};
use interface_kit::{
    BarScroll, DescribesControls, Property, ScrollViewOptions, Theme, View, column, scroll_view,
    scrolled_bar,
};
use reactive_values::{Reactive, Readable, derived};

use crate::bar_views::{
    TestApp, fills_in, finger, four_buttons_with_a_divider_among_them, presses_drawn,
};
use crate::drawn_words::{check_words, drawn_in_words, drawn_inside_the_bar};
use crate::support::{drawn, finger_event_of};
use crate::view_tree::{
    Action, Values, at, drawn_presses, frame_at, pointer_at, presses, rect, sized, started_app,
    started_app_on, state,
};

pub const NARROW_BAR: ScrollerName = ScrollerName("narrow bar");

pub fn narrow_bar_of(width: impl Property<f32>, kept: Option<Reactive<f64>>) -> View<Action> {
    scrolled_bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        u8::MAX,
        BarScroll {
            scroller: NARROW_BAR,
            width,
            offset_kept_in: kept,
            leading_end_jump_count: 0,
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
    scroll_sideways(app, millis, ScrollPhase::Wheel, pixels);
}

pub fn scroll_sideways(
    app: &mut TestApp,
    millis: u64,
    phase: ScrollPhase,
    pixels: f32,
) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Scroll(ScrollEvent {
            delta: ScrollDelta::Pixels(Vector::new(pixels, 0.0)),
            phase,
            position: Point::new(150.0, 68.0),
            modifiers: Modifiers::NONE,
        }),
    ))
}

pub fn column_whose_press_hides_inner() -> View<Action> {
    column(())
        .style(sized(50.0, 20.0))
        .on_press(Action::HideInner)
}

#[test]
fn a_narrow_bar_draws_its_items_scrolled_along_inside_its_capsule() {
    let mut app = started_app(narrow_bar, Size::new(400.0, 200.0), 1.0);

    check_words(
        &drawn_in_words(&drawn(&app.draw_frame(frame_at(0)))),
        &[
            "shadow 100,50 120x36 radius 18 drop 6 blur 16 #00000021",
            "rounded 100,50 120x36 radius 18 #fffefceb",
            "stroke 118,50.5 202,50.5 219.5,68 219.5,68 202,85.5 118,85.5 100.5,68 100.5,68 118,50.5 width 1 #37342c1f",
            "clip 100,50 120x36 radius 18",
            "  1 glyphs 113,73 #37342cff",
            "  rounded 133,55 26x26 radius 13 #e5e4e1ff",
            "  1 glyphs 144,73 #37342cff",
            "  rect 164,60 1x16 #37342c26",
            "  1 glyphs 178,73 #37342cff",
            "  5 glyphs 208,73 #37342cff",
        ],
    );

    wheel_sideways(&mut app, 10, 20.0);
    check_words(
        &drawn_inside_the_bar(&app.draw_frame(frame_at(20))),
        &[
            "1 glyphs 93,73 #37342cff",
            "rounded 113,55 26x26 radius 13 #e5e4e1ff",
            "1 glyphs 124,73 #37342cff",
            "rect 144,60 1x16 #37342c26",
            "1 glyphs 158,73 #37342cff",
            "5 glyphs 188,73 #37342cff",
        ],
    );
}

fn bar_wider_than_its_buttons(_: &Values) -> View<Action> {
    narrow_bar_of(200.0, None)
}

fn bar_narrower_by_less_than_a_button(_: &Values) -> View<Action> {
    narrow_bar_of(140.0, None)
}

#[test]
fn a_bar_stops_at_the_end_of_its_scroll_and_one_wider_than_its_buttons_starts_them_at_its_leading_end()
 {
    let size = Size::new(400.0, 200.0);
    let mut at_end = started_app(bar_narrower_by_less_than_a_button, size, 1.0);
    at_end.draw_frame(frame_at(0));
    wheel_sideways(&mut at_end, 10, 500.0);
    check_words(
        &drawn_inside_the_bar(&at_end.draw_frame(frame_at(20))),
        &[
            "1 glyphs 97,73 #37342cff",
            "rounded 117,55 26x26 radius 13 #e5e4e1ff",
            "1 glyphs 128,73 #37342cff",
            "rect 148,60 1x16 #37342c26",
            "1 glyphs 162,73 #37342cff",
            "5 glyphs 192,73 #37342cff",
        ],
    );

    let mut wide = started_app(bar_wider_than_its_buttons, size, 1.0);
    check_words(
        &drawn_in_words(&drawn(&wide.draw_frame(frame_at(0)))),
        &[
            "shadow 100,50 200x36 radius 18 drop 6 blur 16 #00000021",
            "rounded 100,50 200x36 radius 18 #fffefceb",
            "stroke 118,50.5 282,50.5 299.5,68 299.5,68 282,85.5 118,85.5 100.5,68 100.5,68 118,50.5 width 1 #37342c1f",
            "clip 100,50 200x36 radius 18",
            "  1 glyphs 113,73 #37342cff",
            "  rounded 133,55 26x26 radius 13 #e5e4e1ff",
            "  1 glyphs 144,73 #37342cff",
            "  rect 164,60 1x16 #37342c26",
            "  1 glyphs 178,73 #37342cff",
            "  5 glyphs 208,73 #37342cff",
        ],
    );
}

#[test]
fn a_trackpad_scrolls_the_bar() {
    let mut app = started_app(narrow_bar, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    scroll_sideways(&mut app, 10, ScrollPhase::FingerStart, 0.0);
    scroll_sideways(&mut app, 20, ScrollPhase::FingerMove, 20.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        fills_in(&frame, Theme::LIGHT.on_fill),
        vec![rect(113.0, 55.0, 26.0, 26.0)]
    );
}

fn view_in_a_scroll_view_up_and_down(values: &Values) -> View<Action> {
    let options = ScrollViewOptions {
        scroller: ScrollerName("up and down"),
        axis: ScrollAxis::Vertical,
        scroll_bar: ScrollBar::Hidden,
        line_length: 20.0,
    };
    let pressed_view = column(())
        .style(sized(100.0, 300.0))
        .on_release(Action::PressedInner);
    column((
        scroll_view(options, pressed_view).style(sized(100.0, 100.0)),
        presses(values),
    ))
}

#[test]
fn a_drag_that_any_scroll_view_takes_lets_go_of_the_press_it_began_with() {
    let size = Size::new(400.0, 200.0);
    let mut app = started_app(view_in_a_scroll_view_up_and_down, size, 1.0);
    app.draw_frame(frame_at(0));
    let mut finger_in_view = |millis, phase, y| {
        finger(&mut app, millis, finger_event_of(1, phase, 50.0, y));
    };

    finger_in_view(10, PointerPhase::Down, 68.0);
    finger_in_view(20, PointerPhase::Up, 68.0);
    finger_in_view(40, PointerPhase::Down, 68.0);
    finger_in_view(50, PointerPhase::Move, 40.0);
    finger_in_view(400, PointerPhase::Up, 40.0);

    assert_eq!(presses_drawn(&mut app, 410), vec![Action::PressedInner]);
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

fn very_narrow_bar_and_presses(values: &Values) -> View<Action> {
    column((narrow_bar_of(60.0, None), presses(values)))
}

fn tap_where_clear_comes_into_sight(app: &mut TestApp) -> Vec<Action> {
    finger_at(app, 50, PointerPhase::Down, 120.0);
    finger_at(app, 60, PointerPhase::Up, 120.0);
    presses_drawn(app, 70)
}

#[test]
fn a_press_on_a_button_scrolled_into_sight_sends_its_action() {
    let mut app = started_app(very_narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    wheel_sideways(&mut app, 10, 96.0);

    assert_eq!(
        tap_where_clear_comes_into_sight(&mut app),
        vec![Action::HideInner]
    );
}

#[test]
fn on_a_host_with_scrollers_a_press_on_a_button_scrolled_into_sight_sends_its_action() {
    let mut host_state = state(Size::new(400.0, 200.0), 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    let mut app = started_app_on(very_narrow_bar_and_presses, host_state);
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());
    app.handle_event(at(
        10,
        HostEventKind::ScrollerMoved {
            scroller: NARROW_BAR,
            scroller_offset: 96.0,
            motion: ScrollerMotion::Settled,
        },
    ));

    assert_eq!(
        tap_where_clear_comes_into_sight(&mut app),
        vec![Action::HideInner]
    );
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

#[test]
fn a_finger_s_press_on_a_scrolled_bar_s_padding_goes_to_the_nearest_button() {
    let mut app = started_app(narrow_bar_and_presses, Size::new(400.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));
    wheel_sideways(&mut app, 10, 20.0);

    finger(
        &mut app,
        20,
        finger_event_of(1, PointerPhase::Down, 125.0, 85.0),
    );
    finger(
        &mut app,
        30,
        finger_event_of(1, PointerPhase::Up, 125.0, 85.0),
    );

    assert_eq!(presses_drawn(&mut app, 40), vec![Action::PressedInner]);
}

fn faded_narrow_bar(_: &Values) -> View<Action> {
    scrolled_bar(
        Theme::LIGHT,
        Point::new(100.0, 50.0),
        128,
        BarScroll {
            scroller: NARROW_BAR,
            width: 120.0,
            offset_kept_in: None,
            leading_end_jump_count: 0,
        },
        four_buttons_with_a_divider_among_them(),
    )
}

#[test]
fn a_faded_narrow_bar_is_the_whole_bar_laid_over_what_is_behind_at_part_of_its_opacity() {
    let size = Size::new(400.0, 200.0);
    let mut faded = started_app(faded_narrow_bar, size, 1.0);
    let mut whole = started_app(narrow_bar, size, 1.0);

    let items = drawn(&faded.draw_frame(frame_at(0)));

    let [DisplayItem::Group(group)] = items.items() else {
        panic!("expected the bar in one faded group, not {items:?}");
    };
    assert_eq!(group.opacity, 128);
    assert_eq!(group.items, drawn(&whole.draw_frame(frame_at(0))));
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

const KEPT_OFFSET_MARK_COLOUR: Colour = Colour::opaque(1, 2, 3);

fn mark_at(offset: f64) -> DisplayItem {
    DisplayItem::FillRoundedRect {
        rect: Rect::new(
            Point::new(pixels_from_f64(offset), 0.0),
            Size::new(1.0, 1.0),
        ),
        corner_radius: 0.0,
        colour: KEPT_OFFSET_MARK_COLOUR,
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
        fills_in(&app.draw_frame(frame_at(20)), KEPT_OFFSET_MARK_COLOUR),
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

fn bar_a_press_jumps_to_its_leading_end(values: &Values) -> View<Action> {
    let not_asked = values.inner_shown;
    let jumps = derived("bar jumps", move || u32::from(!not_asked.get()));
    column((
        column_whose_press_hides_inner(),
        scrolled_bar(
            Theme::LIGHT,
            Point::new(100.0, 50.0),
            u8::MAX,
            BarScroll {
                scroller: NARROW_BAR,
                width: 120.0,
                offset_kept_in: None,
                leading_end_jump_count: jumps,
            },
            four_buttons_with_a_divider_among_them(),
        ),
    ))
}

#[test]
fn a_bar_asked_to_jumps_back_to_its_leading_end_and_still_scrolls() {
    let size = Size::new(400.0, 200.0);
    let mut app = started_app(bar_a_press_jumps_to_its_leading_end, size, 1.0);
    app.draw_frame(frame_at(0));
    let mut on_button_after = |millis, event: &mut dyn FnMut(&mut TestApp)| {
        event(&mut app);
        fills_in(&app.draw_frame(frame_at(millis)), Theme::LIGHT.on_fill)
    };

    let scrolled = on_button_after(20, &mut |app| wheel_sideways(app, 10, 20.0));
    let jumped = on_button_after(40, &mut |app| {
        pointer_at(app, 30, PointerPhase::Down, 10.0, 10.0);
    });
    let scrolled_again = on_button_after(60, &mut |app| wheel_sideways(app, 50, 20.0));

    assert_eq!(scrolled, vec![rect(113.0, 55.0, 26.0, 26.0)]);
    assert_eq!(jumped, vec![rect(133.0, 55.0, 26.0, 26.0)]);
    assert_eq!(scrolled_again, vec![rect(113.0, 55.0, 26.0, 26.0)]);
}

#[test]
fn on_a_host_with_scrollers_a_bar_asked_to_jumps_its_scroller_back() {
    let mut host_state = state(Size::new(400.0, 200.0), 1.0);
    host_state.abilities.scrolling = Scrolling::HostScroller;
    let mut app = started_app_on(bar_a_press_jumps_to_its_leading_end, host_state);
    app.draw_frame(frame_at(0));
    app.drain_requests(&mut Vec::new());
    app.handle_event(at(
        10,
        HostEventKind::ScrollerMoved {
            scroller: NARROW_BAR,
            scroller_offset: 20.0,
            motion: ScrollerMotion::Decelerating,
        },
    ));
    app.draw_frame(frame_at(20));
    app.drain_requests(&mut Vec::new());

    pointer_at(&mut app, 30, PointerPhase::Down, 10.0, 10.0);
    app.draw_frame(frame_at(40));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    let moves: Vec<(f64, ScrollerMove)> = requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::SetScroller(scroller) => Some((scroller.scroller_offset, scroller.moved)),
            _ => None,
        })
        .collect();
    assert_eq!(moves, vec![(0.0, ScrollerMove::Jump)]);
}

fn bar_whose_width_a_press_changes(values: &Values) -> View<Action> {
    let narrow = values.inner_shown;
    let width = derived("bar width", move || if narrow.get() { 60.0 } else { 90.0 });
    column((narrow_bar_of(width, None), column_whose_press_hides_inner()))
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
