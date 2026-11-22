use host_ios::{CaretPlace, CaretTap, FingerPoint};

const CARET: CaretPlace = CaretPlace {
    x: 79.0,
    top: 360.0,
    bottom: 376.0,
};

fn taps_caret(x: f64, y: f64) -> bool {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x, y }, Some(CARET), 10.0);
    tap.finger_lifted(10.05)
}

#[test]
fn a_finger_lifted_where_it_touched_down_on_the_caret_is_a_tap_on_the_caret() {
    assert!(taps_caret(79.0, 368.0));
}

#[test]
fn a_finger_held_still_on_the_caret_for_2_seconds_still_taps_it() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);

    assert!(tap.finger_lifted(12.0));
}

#[test]
fn a_finger_down_8_points_beside_the_caret_taps_it_and_9_points_beside_does_not() {
    assert!(taps_caret(71.0, 368.0));
    assert!(taps_caret(87.0, 368.0));
    assert!(!taps_caret(70.0, 368.0));
    assert!(!taps_caret(88.0, 368.0));
}

#[test]
fn a_finger_down_2_points_above_or_below_the_caret_s_line_taps_it_and_3_points_does_not() {
    assert!(taps_caret(79.0, 358.0));
    assert!(taps_caret(79.0, 378.0));
    assert!(!taps_caret(79.0, 357.0));
    assert!(!taps_caret(79.0, 379.0));
}

#[test]
fn a_finger_that_moves_4_points_still_taps_the_caret() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    tap.finger_at(FingerPoint { x: 83.0, y: 368.0 });

    assert!(tap.holds());
    assert!(tap.finger_lifted(10.1));
}

#[test]
fn a_finger_that_moves_5_points_drags_and_taps_nothing_even_back_where_it_started() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    tap.finger_at(FingerPoint { x: 84.0, y: 368.0 });

    assert!(!tap.holds());

    tap.finger_at(FingerPoint { x: 79.0, y: 368.0 });

    assert!(!tap.holds());
    assert!(!tap.finger_lifted(10.3));
}

#[test]
fn a_finger_down_with_no_caret_taps_nothing() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, None, 10.0);

    assert!(!tap.holds());
    assert!(!tap.finger_lifted(10.05));
}

#[test]
fn a_finger_the_platform_takes_away_taps_nothing() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    tap.finger_cancelled(10.05);

    assert!(!tap.holds());
    assert!(!tap.finger_lifted(10.05));
}

#[test]
fn a_lifted_finger_holds_nothing() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    let _ = tap.finger_lifted(10.05);

    assert!(!tap.holds());
}

#[test]
fn a_touch_down_0_3_seconds_after_the_last_lift_is_the_platform_s_double_tap_and_taps_nothing() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    assert!(tap.finger_lifted(10.05));

    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.35);

    assert!(!tap.holds());
    assert!(!tap.finger_lifted(10.4));
}

#[test]
fn a_touch_down_0_4_seconds_after_the_last_lift_taps_the_caret_again() {
    let mut tap = CaretTap::default();
    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.0);
    assert!(tap.finger_lifted(10.05));

    tap.finger_down(FingerPoint { x: 79.0, y: 368.0 }, Some(CARET), 10.45);

    assert!(tap.finger_lifted(10.5));
}
