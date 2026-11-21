use host::ios::{HandleEdgeScrolling, SeenSpan};

const SEEN: SeenSpan = SeenSpan {
    top: 62.0,
    bottom: 840.0,
};

const SEEN_ABOVE_KEYBOARD: SeenSpan = SeenSpan {
    top: 62.0,
    bottom: 540.0,
};

fn to_hundredths(points: f64) -> f64 {
    (points * 100.0).round() / 100.0
}

#[test]
fn a_finger_held_near_the_bottom_for_a_second_scrolls_down_21_points() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(869.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(101.0)), 21.25);
}

#[test]
fn a_finger_held_at_the_bottom_of_the_status_bar_scrolls_up() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(64.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(100.5)), -9.25);
}

#[test]
fn a_finger_held_over_the_status_bar_scrolls_up() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(4.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(100.5)), -9.25);
}

#[test]
fn a_finger_6_points_below_the_status_bar_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(68.0, SEEN, 0.0);

    assert!(!scrolling.is_scrolling());
}

#[test]
fn a_finger_held_still_at_the_top_for_two_seconds_scrolls_up_on_the_top_curve() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(62.0, SEEN, 0.0);

    let by_half_seconds: Vec<f64> = (1..=4)
        .map(|half| to_hundredths(scrolling.advance(f64::from(half) / 2.0)))
        .collect();

    assert_eq!(by_half_seconds, [-9.25, -23.35, -277.25, -3_038.75]);
}

#[test]
fn a_finger_that_moves_at_the_top_once_it_scrolls_fast_starts_slow_again() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(62.0, SEEN, 0.0);
    scrolling.advance(1.5);
    scrolling.finger_at(63.0, SEEN, 1.5);

    assert_eq!(to_hundredths(scrolling.advance(2.0)), -9.25);
}

#[test]
fn a_finger_that_moves_at_the_top_while_it_scrolls_slowly_keeps_its_time_held() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(62.0, SEEN, 0.0);
    scrolling.advance(1.0);
    scrolling.finger_at(63.0, SEEN, 1.0);

    assert_eq!(to_hundredths(scrolling.advance(1.5)), -277.25);
}

#[test]
fn a_finger_that_moves_at_the_bottom_keeps_its_time_held() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(2.0);
    scrolling.finger_at(868.0, SEEN, 2.0);

    assert_eq!(to_hundredths(scrolling.advance(2.5)), 4_222.64);
}

#[test]
fn above_the_keyboard_a_finger_25_points_over_it_scrolls_down() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(565.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(scrolling.is_scrolling());
    assert_eq!(to_hundredths(scrolling.advance(0.5)), 7.75);
}

#[test]
fn above_the_keyboard_a_finger_15_points_over_it_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(555.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(!scrolling.is_scrolling());
}

#[test]
fn the_speed_grows_with_the_time_held_in_steps_of_each_refresh() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(873.0, SEEN, 0.0);

    let by_half_seconds: Vec<f64> = (1..=6)
        .map(|half| to_hundredths(scrolling.advance(f64::from(half) / 2.0)))
        .collect();

    assert_eq!(
        by_half_seconds,
        [7.75, 13.5, 30.75, 144.05, 4_222.64, 7_642.86]
    );
}

#[test]
fn after_three_seconds_it_keeps_17000_points_a_second() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(3.0);

    assert_eq!(to_hundredths(scrolling.advance(4.0)), 17_000.0);
}

#[test]
fn a_finger_23_points_past_the_bottom_of_what_is_seen_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(863.0, SEEN, 0.0);

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}

#[test]
fn a_finger_moved_within_the_band_keeps_its_time_held() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(866.0, SEEN, 0.0);
    scrolling.advance(0.5);
    scrolling.finger_at(872.0, SEEN, 0.5);

    assert_eq!(to_hundredths(scrolling.advance(1.0)), 13.5);
}

#[test]
fn a_finger_that_leaves_the_band_and_comes_back_starts_slow_again() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(2.0);
    scrolling.finger_at(500.0, SEEN, 2.0);
    scrolling.finger_at(870.0, SEEN, 2.0);

    assert_eq!(to_hundredths(scrolling.advance(2.5)), 7.75);
}

#[test]
fn a_lifted_finger_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.finger_lifted();

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}
