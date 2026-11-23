use geometry::{Point, Vector};
use host_contract::{Modifiers, ScrollDelta, ScrollEvent, ScrollPhase};
use host_macos::{AcrossAxisGestures, AppKitScroll, ScrollEventPhase};

const PLACE: Point = Point::new(300.0, 200.0);

const fn trackpad(gesture: ScrollEventPhase, dx: f64, dy: f64) -> AppKitScroll {
    AppKitScroll {
        scrolling_delta: (dx, dy),
        precise: true,
        gesture,
        momentum: ScrollEventPhase::Absent,
        position: PLACE,
    }
}

const fn momentum(dx: f64) -> AppKitScroll {
    AppKitScroll {
        momentum: ScrollEventPhase::Changed,
        ..trackpad(ScrollEventPhase::Absent, dx, 0.0)
    }
}

const fn passed(phase: ScrollPhase, x: f32, y: f32) -> ScrollEvent {
    ScrollEvent {
        delta: ScrollDelta::Pixels(Vector::new(x, y)),
        phase,
        position: PLACE,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_gesture_first_moving_sideways_is_passed_on_without_its_momentum() {
    let mut gestures = AcrossAxisGestures::default();
    let passed_on: Vec<Option<Vec<ScrollEvent>>> = [
        trackpad(ScrollEventPhase::MayBegin, 0.0, 0.0),
        trackpad(ScrollEventPhase::Began, 6.0, 2.0),
        trackpad(ScrollEventPhase::Changed, 10.0, 12.0),
        trackpad(ScrollEventPhase::Ended, 0.0, 0.0),
        momentum(30.0),
    ]
    .into_iter()
    .map(|scroll| gestures.pass_on(scroll))
    .collect();
    assert_eq!(
        passed_on,
        vec![
            None,
            Some(vec![
                passed(ScrollPhase::FingerStart, 0.0, 0.0),
                passed(ScrollPhase::FingerMove, -6.0, -2.0),
            ]),
            Some(vec![passed(ScrollPhase::FingerMove, -10.0, -12.0)]),
            Some(vec![passed(ScrollPhase::FingerEnd, 0.0, 0.0)]),
            Some(vec![]),
        ]
    );
}

#[test]
fn a_gesture_first_moving_up_and_down_stays_the_scroll_view_s_to_its_end() {
    let mut gestures = AcrossAxisGestures::default();
    let passed_on: Vec<Option<Vec<ScrollEvent>>> = [
        trackpad(ScrollEventPhase::Began, 2.0, 6.0),
        trackpad(ScrollEventPhase::Changed, 30.0, 1.0),
        trackpad(ScrollEventPhase::Ended, 0.0, 0.0),
        momentum(30.0),
        trackpad(ScrollEventPhase::Began, 9.0, 0.0),
    ]
    .into_iter()
    .map(|scroll| gestures.pass_on(scroll))
    .collect();
    assert_eq!(
        passed_on,
        vec![
            None,
            None,
            None,
            None,
            Some(vec![
                passed(ScrollPhase::FingerStart, 0.0, 0.0),
                passed(ScrollPhase::FingerMove, -9.0, 0.0),
            ]),
        ]
    );
}

#[test]
fn a_wheel_s_click_is_passed_on_in_lines_when_it_is_mostly_sideways() {
    let mut gestures = AcrossAxisGestures::default();
    let click = |dx, dy| AppKitScroll {
        precise: false,
        ..trackpad(ScrollEventPhase::Absent, dx, dy)
    };
    assert_eq!(gestures.pass_on(click(0.0, 2.0)), None);
    assert_eq!(
        gestures.pass_on(click(-2.0, 1.0)),
        Some(vec![ScrollEvent {
            delta: ScrollDelta::Lines(Vector::new(2.0, -1.0)),
            phase: ScrollPhase::Wheel,
            position: PLACE,
            modifiers: Modifiers::NONE,
        }])
    );
}
