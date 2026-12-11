use std::time::Duration;

use geometry::{Point, Size, Vector};
use host_contract::{
    HostRequest, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase, WindowGrowth, WindowGrowthMotion,
};
use interface_kit::{OpenSidebars, SidePanelsSwipe};

use crate::side_panels_under_test::{
    BOTH_OPEN, LEFT_OPEN, NONE_OPEN, PanelsUnderTest, RIGHT_OPEN, at, panels_in, room,
};

const LINE_LENGTH: f32 = 10.0;

fn opened(open: OpenSidebars) -> PanelsUnderTest {
    panels_in(open, room(1600.0, WindowGrowth::EitherSide))
}

const fn scroll(phase: ScrollPhase, delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        delta,
        phase,
        position: Point::new(800.0, 400.0),
        modifiers: Modifiers::NONE,
    }
}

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

fn swipe(sidebars: &PanelsUnderTest, start: u64, moves: &[(f32, f32)]) -> SidePanelsSwipe {
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(start));
    let mut time = start;
    for &(right, down) in moves {
        time += 10;
        let _ = sidebars
            .place
            .take_swipe(&fingers_move(right, down), LINE_LENGTH, at(time));
    }
    sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(time + 10))
}

fn progresses(sidebars: &PanelsUnderTest) -> (f32, f32) {
    let places = sidebars.places();
    (places.left.progress, places.right.progress)
}

#[test]
fn a_swipe_decides_nothing_until_its_travel_passes_8() {
    let sidebars = opened(NONE_OPEN);
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    let first = sidebars
        .place
        .take_swipe(&fingers_move(5.0, 0.0), LINE_LENGTH, at(10));
    assert!(!first.taken);
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
    let second = sidebars
        .place
        .take_swipe(&fingers_move(5.0, 0.0), LINE_LENGTH, at(20));
    assert!(second.taken);
    assert_eq!(progresses(&sidebars), (0.04, 0.0));
}

#[test]
fn a_swipe_to_the_right_with_both_closed_follows_the_fingers_into_the_notes_sidebar() {
    let sidebars = opened(NONE_OPEN);
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    for time in (10..=50).step_by(10) {
        let moved = sidebars
            .place
            .take_swipe(&fingers_move(25.0, 1.0), LINE_LENGTH, at(time));
        assert!(moved.taken);
    }
    assert_eq!(progresses(&sidebars), (0.5, 0.0));
    assert_eq!(sidebars.places().left.shown.size.width, 125.0);
}

#[test]
fn a_gesture_mostly_up_and_down_is_left_alone_to_its_end() {
    let sidebars = opened(NONE_OPEN);
    let lifted = swipe(&sidebars, 0, &[(6.0, 9.0), (30.0, 0.0), (30.0, 0.0)]);
    assert_eq!(lifted, SidePanelsSwipe::default());
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
}

#[test]
fn letting_go_past_half_way_opens_and_short_of_it_closes() {
    let past = opened(NONE_OPEN);
    let lifted = swipe(
        &past,
        0,
        &[(50.0, 0.0), (50.0, 0.0), (30.0, 0.0), (2.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    assert!(lifted.taken);
    let short = opened(NONE_OPEN);
    let lifted = swipe(&short, 0, &[(50.0, 0.0), (50.0, 0.0), (2.0, 0.0)]);
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
}

#[test]
fn a_flick_settles_the_way_it_was_last_going() {
    let opening = opened(NONE_OPEN);
    let lifted = swipe(&opening, 0, &[(20.0, 0.0), (20.0, 0.0), (4.0, 0.0)]);
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    let closing = opened(NONE_OPEN);
    let lifted = swipe(
        &closing,
        0,
        &[(100.0, 0.0), (100.0, 0.0), (-20.0, 0.0), (-4.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
}

#[test]
fn a_sidebar_let_go_part_way_springs_to_where_it_settles() {
    let mut sidebars = opened(NONE_OPEN);
    let _ = swipe(&sidebars, 0, &[(100.0, 0.0), (100.0, 0.0)]);
    assert_eq!(progresses(&sidebars), (0.8, 0.0));
    sidebars.advance(at(2000));
    assert_eq!(progresses(&sidebars), (1.0, 0.0));
    assert!(!sidebars.asks_for_frames_to_keep_moving());
}

#[test]
fn a_swipe_that_would_close_a_shown_sidebar_is_locked_to_it() {
    let sidebars = opened(BOTH_OPEN);
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(115.0, 0.0), LINE_LENGTH, at(10));
    assert_eq!(progresses(&sidebars), (1.0, 0.5));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(200.0, 0.0), LINE_LENGTH, at(20));
    assert_eq!(progresses(&sidebars), (1.0, 0.0));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(-300.0, 0.0), LINE_LENGTH, at(30));
    assert_eq!(progresses(&sidebars), (1.0, 1.0));
    let lifted = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(40));
    assert_eq!(lifted.settled_open, Some(BOTH_OPEN));
}

#[test]
fn a_free_swipe_closes_the_sidebar_it_opened_and_carries_on_into_the_other() {
    let sidebars = opened(NONE_OPEN);
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(125.0, 0.0), LINE_LENGTH, at(10));
    assert_eq!(progresses(&sidebars), (0.5, 0.0));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(-240.0, 0.0), LINE_LENGTH, at(20));
    assert_eq!(progresses(&sidebars), (0.0, 0.5));
    let lifted = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(30));
    assert_eq!(lifted.settled_open, Some(RIGHT_OPEN));
}

#[test]
fn a_swipe_to_the_left_from_the_open_notes_sidebar_closes_only_it() {
    let sidebars = opened(LEFT_OPEN);
    let lifted = swipe(&sidebars, 0, &[(-300.0, 0.0), (-150.0, 0.0), (-4.0, 0.0)]);
    assert_eq!(lifted.settled_open, Some(NONE_OPEN));
    assert_eq!(progresses(&sidebars), (0.0, 0.0));
}

#[test]
fn a_free_swipe_from_an_open_sidebar_closes_it_on_the_way_back_and_opens_the_other() {
    let sidebars = opened(LEFT_OPEN);
    let lifted = swipe(
        &sidebars,
        0,
        &[(20.0, 0.0), (-300.0, 0.0), (-150.0, 0.0), (-4.0, 0.0)],
    );
    assert_eq!(lifted.settled_open, Some(RIGHT_OPEN));
}

#[test]
fn a_swipe_asks_for_no_room_until_the_fingers_lift() {
    let sidebars = panels_in(NONE_OPEN, room(800.0, WindowGrowth::EitherSide));
    let mut requests = Vec::new();
    sidebars.place.drain_requests(&mut requests);
    let _ = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerStart), LINE_LENGTH, at(0));
    let _ = sidebars
        .place
        .take_swipe(&fingers_move(200.0, 0.0), LINE_LENGTH, at(10));
    let mut requests = Vec::new();
    sidebars.place.drain_requests(&mut requests);
    assert_eq!(requests, vec![HostRequest::Frame]);
    let lifted = sidebars
        .place
        .take_swipe(&fingers(ScrollPhase::FingerEnd), LINE_LENGTH, at(20));
    assert_eq!(lifted.settled_open, Some(LEFT_OPEN));
    sidebars.place.set_open(LEFT_OPEN, at(20));
    let mut requests = Vec::new();
    sidebars.place.drain_requests(&mut requests);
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
    let sidebars = opened(NONE_OPEN);
    let mut stepped = Vec::new();
    for time in (0..=120).step_by(20) {
        let response = sidebars
            .place
            .take_swipe(&wheel_lines(2.0, 0.5), LINE_LENGTH, at(time));
        stepped.push(response.settled_open);
    }
    assert_eq!(
        stepped,
        vec![None, None, None, Some(LEFT_OPEN), None, None, None]
    );
    sidebars.place.set_open(LEFT_OPEN, at(120));
    let after_quiet = (0..4)
        .map(|step| {
            sidebars
                .place
                .take_swipe(&wheel_lines(-2.0, 0.0), LINE_LENGTH, at(500 + step * 20))
                .settled_open
        })
        .collect::<Vec<_>>();
    assert_eq!(after_quiet, vec![None, None, None, Some(NONE_OPEN)]);
}

#[test]
fn a_wheel_counts_only_clicks_more_sideways_than_up_and_down_and_forgets_after_300_ms() {
    let sidebars = opened(RIGHT_OPEN);
    let mut stepped = Vec::new();
    for (time, right, down) in [
        (0, 4.0, 0.0),
        (20, 4.0, 5.0),
        (400, 4.0, 0.0),
        (420, 2.0, 0.0),
        (440, 1.0, 0.0),
    ] {
        let response = sidebars
            .place
            .take_swipe(&wheel_lines(right, down), LINE_LENGTH, at(time));
        stepped.push(response.settled_open);
    }
    assert_eq!(stepped, vec![None, None, None, None, Some(NONE_OPEN)]);
}
