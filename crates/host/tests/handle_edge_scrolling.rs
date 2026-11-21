use host::ios::HandleEdgeScrolling;

const VIEW_HEIGHT: f64 = 874.0;

fn to_hundredths(points: f64) -> f64 {
    (points * 100.0).round() / 100.0
}

#[test]
fn a_finger_held_near_the_bottom_for_a_second_scrolls_down_21_points() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(869.0, VIEW_HEIGHT, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(101.0)), 21.25);
}

#[test]
fn a_finger_held_near_the_top_scrolls_up() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(4.0, VIEW_HEIGHT, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(100.5)), -7.75);
}

#[test]
fn the_speed_grows_with_the_time_held_in_steps_of_each_refresh() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(873.0, VIEW_HEIGHT, 0.0);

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
    scrolling.finger_at(870.0, VIEW_HEIGHT, 0.0);
    scrolling.advance(3.0);

    assert_eq!(to_hundredths(scrolling.advance(4.0)), 17_000.0);
}

#[test]
fn a_finger_11_points_from_the_edge_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(863.0, VIEW_HEIGHT, 0.0);

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}

#[test]
fn a_finger_moved_within_the_band_keeps_its_time_held() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(866.0, VIEW_HEIGHT, 0.0);
    scrolling.advance(0.5);
    scrolling.finger_at(872.0, VIEW_HEIGHT, 0.5);

    assert_eq!(to_hundredths(scrolling.advance(1.0)), 13.5);
}

#[test]
fn a_finger_that_leaves_the_band_and_comes_back_starts_slow_again() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, VIEW_HEIGHT, 0.0);
    scrolling.advance(2.0);
    scrolling.finger_at(500.0, VIEW_HEIGHT, 2.0);
    scrolling.finger_at(870.0, VIEW_HEIGHT, 2.0);

    assert_eq!(to_hundredths(scrolling.advance(2.5)), 7.75);
}

#[test]
fn a_lifted_finger_scrolls_nothing() {
    let mut scrolling = HandleEdgeScrolling::default();
    scrolling.finger_at(870.0, VIEW_HEIGHT, 0.0);
    scrolling.finger_lifted();

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}
