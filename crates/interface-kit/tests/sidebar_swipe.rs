use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    HostRequest, HostTime, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase, WindowGrowth,
    WindowGrowthMotion,
};
use interface_kit::{
    OpenSidebars, SidebarWidthRange, SidebarWidths, Sidebars, SidebarsResponse, SidebarsRoom,
    SidebarsSizes, Theme,
};

const SIZES: SidebarsSizes = SidebarsSizes {
    left: SidebarWidthRange {
        least: 230.0,
        most: 400.0,
    },
    right: SidebarWidthRange {
        least: 230.0,
        most: 500.0,
    },
    middle_widest: 688.0,
    middle_least: 440.0,
    least_height: 360.0,
};

const WIDTHS: SidebarWidths = SidebarWidths {
    left: 250.0,
    right: 230.0,
};

const NONE_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: false,
};

const LEFT_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: false,
};

const RIGHT_OPEN: OpenSidebars = OpenSidebars {
    left: false,
    right: true,
};

const BOTH_OPEN: OpenSidebars = OpenSidebars {
    left: true,
    right: true,
};

const LINE_LENGTH: f32 = 10.0;

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn room(width: f32) -> SidebarsRoom {
    SidebarsRoom {
        area: Size::new(width, 800.0),
        window_growth: WindowGrowth::EitherSide,
        reduce_motion: false,
        window_buttons: None,
    }
}

fn opened(open: OpenSidebars) -> Sidebars {
    Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(open, room(1600.0), at(0))
}

const fn scroll(phase: ScrollPhase, delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        delta,
        phase,
        position: Point::new(800.0, 400.0),
        modifiers: Modifiers::NONE,
    }
}

/// The fingers moving `right` pixels to the right and `down` pixels down, whose scroll delta is the other way.
const fn fingers_move(right: f32, down: f32) -> ScrollEvent {
    scroll(
        ScrollPhase::FingerMove,
        ScrollDelta::Pixels(Vector::new(-right, -down)),
    )
}

const fn fingers(phase: ScrollPhase) -> ScrollEvent {
    scroll(phase, ScrollDelta::Pixels(Vector::new(0.0, 0.0)))
}

const fn wheel_lines(right: f32, down: f32) -> ScrollEvent {
    scroll(
        ScrollPhase::Wheel,
        ScrollDelta::Lines(Vector::new(-right, -down)),
    )
}

/// Plays a gesture of the fingers: down at `start`, each move of `moves` 10 ms after the one before, and up 10 ms
/// after the last, giving what the fingers lifting answered.
fn swipe(sidebars: &mut Sidebars, start: u64, moves: &[(f32, f32)]) -> SidebarsResponse {
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(start));
    let mut time = start;
    for &(right, down) in moves {
        time += 10;
        sidebars.handle_scroll(&fingers_move(right, down), LINE_LENGTH, at(time));
    }
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(time + 10))
}

fn progresses(sidebars: &Sidebars) -> (f32, f32) {
    let places = sidebars.places();
    (places.left.progress, places.right.progress)
}

#[test]
fn a_swipe_decides_nothing_until_its_travel_passes_8() {
    let mut sidebars = opened(NONE_OPEN);
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    let first = sidebars.handle_scroll(&fingers_move(5.0, 0.0), LINE_LENGTH, at(10));
    assert!(!first.taken);
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
    let second = sidebars.handle_scroll(&fingers_move(5.0, 0.0), LINE_LENGTH, at(20));
    assert!(second.taken);
    assert_eq!(progresses(&sidebars), (0.04, 0.0));
}

#[test]
fn a_swipe_to_the_right_with_both_closed_follows_the_fingers_into_the_notes_sidebar() {
    let mut sidebars = opened(NONE_OPEN);
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    for time in (10..=50).step_by(10) {
        let moved = sidebars.handle_scroll(&fingers_move(25.0, 1.0), LINE_LENGTH, at(time));
        assert!(moved.taken);
    }
    assert_eq!(progresses(&sidebars), (0.5, 0.0));
    assert_eq!(sidebars.places().left.shown.size.width, 125.0);
}

#[test]
fn a_gesture_mostly_up_and_down_is_left_alone_to_its_end() {
    let mut sidebars = opened(NONE_OPEN);
    let lifted = swipe(&mut sidebars, 0, &[(6.0, 9.0), (30.0, 0.0), (30.0, 0.0)]);
    assert_eq!(lifted, SidebarsResponse::default());
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
}

#[test]
fn letting_go_past_half_way_opens_and_short_of_it_closes() {
    let mut past = opened(NONE_OPEN);
    let lifted = swipe(
        &mut past,
        0,
        &[(50.0, 0.0), (50.0, 0.0), (30.0, 0.0), (2.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    assert!(lifted.taken);
    let mut short = opened(NONE_OPEN);
    let lifted = swipe(&mut short, 0, &[(50.0, 0.0), (50.0, 0.0), (2.0, 0.0)]);
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
}

#[test]
fn a_flick_settles_the_way_it_was_last_going() {
    let mut opening = opened(NONE_OPEN);
    let lifted = swipe(&mut opening, 0, &[(20.0, 0.0), (20.0, 0.0), (4.0, 0.0)]);
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    let mut closing = opened(NONE_OPEN);
    let lifted = swipe(
        &mut closing,
        0,
        &[(100.0, 0.0), (100.0, 0.0), (-20.0, 0.0), (-4.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
}

#[test]
fn a_sidebar_let_go_part_way_springs_to_where_it_settles() {
    let mut sidebars = opened(NONE_OPEN);
    swipe(&mut sidebars, 0, &[(100.0, 0.0), (100.0, 0.0)]);
    assert_eq!(progresses(&sidebars), (0.8, 0.0));
    sidebars.advance(at(2000));
    assert_eq!(progresses(&sidebars), (1.0, 0.0));
    assert!(sidebars.is_still());
}

#[test]
fn a_swipe_that_would_close_a_shown_sidebar_is_locked_to_it() {
    let mut sidebars = opened(BOTH_OPEN);
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    sidebars.handle_scroll(&fingers_move(115.0, 0.0), LINE_LENGTH, at(10));
    assert_eq!(progresses(&sidebars), (1.0, 0.5));
    sidebars.handle_scroll(&fingers_move(200.0, 0.0), LINE_LENGTH, at(20));
    assert_eq!(progresses(&sidebars), (1.0, 0.0));
    sidebars.handle_scroll(&fingers_move(-300.0, 0.0), LINE_LENGTH, at(30));
    assert_eq!(progresses(&sidebars), (1.0, 1.0));
    let lifted = sidebars.handle_scroll(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(40));
    assert_eq!(lifted.settled_open, Some(BOTH_OPEN));
}

#[test]
fn a_free_swipe_closes_the_sidebar_it_opened_and_carries_on_into_the_other() {
    let mut sidebars = opened(NONE_OPEN);
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    sidebars.handle_scroll(&fingers_move(125.0, 0.0), LINE_LENGTH, at(10));
    assert_eq!(progresses(&sidebars), (0.5, 0.0));
    sidebars.handle_scroll(&fingers_move(-240.0, 0.0), LINE_LENGTH, at(20));
    assert_eq!(progresses(&sidebars), (0.0, 0.5));
    let lifted = sidebars.handle_scroll(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(30));
    assert_eq!(lifted.settled_open, Some(RIGHT_OPEN));
}

#[test]
fn a_swipe_to_the_left_from_the_open_notes_sidebar_closes_only_it() {
    let mut sidebars = opened(LEFT_OPEN);
    let lifted = swipe(
        &mut sidebars,
        0,
        &[(-300.0, 0.0), (-150.0, 0.0), (-4.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
}

#[test]
fn a_free_swipe_from_an_open_sidebar_closes_it_on_the_way_back_and_opens_the_other() {
    let mut sidebars = opened(LEFT_OPEN);
    let lifted = swipe(
        &mut sidebars,
        0,
        &[(20.0, 0.0), (-300.0, 0.0), (-150.0, 0.0), (-4.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(RIGHT_OPEN));
}

#[test]
fn a_swipe_asks_for_no_room_until_the_fingers_lift() {
    let mut sidebars =
        Sidebars::new(SIZES, WIDTHS, Theme::LIGHT).opened(NONE_OPEN, room(800.0), at(0));
    let mut requests = Vec::new();
    sidebars.drain_requests(&mut requests);
    sidebars.handle_scroll(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    sidebars.handle_scroll(&fingers_move(200.0, 0.0), LINE_LENGTH, at(10));
    let mut requests = Vec::new();
    sidebars.drain_requests(&mut requests);
    assert_eq!(requests, vec![HostRequest::Frame]);
    let lifted = sidebars.handle_scroll(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(20));
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    sidebars.set_open(LEFT_OPEN, at(20));
    let mut requests = Vec::new();
    sidebars.drain_requests(&mut requests);
    requests.retain(|request| *request != HostRequest::Frame);
    assert_eq!(
        requests,
        vec![
            HostRequest::GrowWindow {
                left: 138.0,
                right: 0.0,
                motion: WindowGrowthMotion::Spring {
                    response: Duration::from_millis(320),
                    damping: 0.85,
                },
            },
            HostRequest::SetMinimumWindowSize(Size::new(690.0, 360.0)),
        ]
    );
}

#[test]
fn a_wheel_that_clicks_sideways_steps_once_at_70_and_waits_for_quiet() {
    let mut sidebars = opened(NONE_OPEN);
    let mut stepped = Vec::new();
    for time in (0..=120).step_by(20) {
        let response = sidebars.handle_scroll(&wheel_lines(2.0, 0.5), LINE_LENGTH, at(time));
        stepped.push(response.settled_open);
    }
    assert_eq!(
        stepped,
        vec![None, None, None, Some(LEFT_OPEN), None, None, None]
    );
    sidebars.set_open(LEFT_OPEN, at(120));
    let after_quiet = (0..4)
        .map(|step| {
            sidebars
                .handle_scroll(&wheel_lines(-2.0, 0.0), LINE_LENGTH, at(500 + step * 20))
                .settled_open
        })
        .collect::<Vec<_>>();
    assert_eq!(after_quiet, vec![None, None, None, Some(NONE_OPEN)]);
}

#[test]
fn a_wheel_counts_only_clicks_more_sideways_than_up_and_down_and_forgets_after_300_ms() {
    let mut sidebars = opened(RIGHT_OPEN);
    let mut stepped = Vec::new();
    for (time, right, down) in [
        (0, 4.0, 0.0),
        (20, 4.0, 5.0),
        (400, 4.0, 0.0),
        (420, 2.0, 0.0),
        (440, 1.0, 0.0),
    ] {
        let response = sidebars.handle_scroll(&wheel_lines(right, down), LINE_LENGTH, at(time));
        stepped.push(response.settled_open);
    }
    assert_eq!(stepped, vec![None, None, None, None, Some(NONE_OPEN)]);
}
