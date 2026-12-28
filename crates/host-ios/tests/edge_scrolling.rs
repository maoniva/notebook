use geometry::{Insets, Point, Rect, Size};
use host_contract::SheetArea;
use host_ios::{
    EdgeScrollRules, EdgeScrolling, FLOATING_CARET_EDGE_RULES, HANDLE_EDGE_RULES, SeenSpan,
};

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

fn distances_by_half_second(
    rules: EdgeScrollRules,
    point_y: f64,
    seen: SeenSpan,
    half_seconds: u32,
) -> Vec<f64> {
    let mut scrolling = EdgeScrolling::new(rules);
    scrolling.finger_at(point_y, seen, 0.0);
    (1..=half_seconds)
        .map(|half| to_hundredths(scrolling.advance(f64::from(half) / 2.0)))
        .collect()
}

#[test]
fn a_finger_held_near_the_bottom_for_a_second_scrolls_down_180_points() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(869.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(101.0)), 180.0);
}

#[test]
fn a_finger_held_at_the_bottom_of_the_status_bar_scrolls_up() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(64.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(100.5)), -75.0);
}

#[test]
fn a_finger_held_over_the_status_bar_scrolls_up() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(4.0, SEEN, 100.0);

    assert_eq!(to_hundredths(scrolling.advance(100.5)), -75.0);
}

#[test]
fn a_finger_6_points_below_the_status_bar_scrolls_nothing() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(68.0, SEEN, 0.0);

    assert!(!scrolling.is_scrolling());
}

#[test]
fn a_finger_held_still_at_the_top_for_two_seconds_scrolls_up_as_fast_as_at_the_bottom() {
    assert_eq!(
        distances_by_half_second(HANDLE_EDGE_RULES, 62.0, SEEN, 4),
        [-75.0, -105.0, -150.0, -210.0]
    );
}

#[test]
fn a_finger_that_moves_at_the_top_keeps_its_time_held() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(62.0, SEEN, 0.0);
    scrolling.advance(1.5);
    scrolling.finger_at(63.0, SEEN, 1.5);

    assert_eq!(to_hundredths(scrolling.advance(2.0)), -210.0);
}

#[test]
fn a_finger_that_moves_at_the_bottom_keeps_its_time_held() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(2.0);
    scrolling.finger_at(868.0, SEEN, 2.0);

    assert_eq!(to_hundredths(scrolling.advance(2.5)), 270.0);
}

#[test]
fn above_the_keyboard_a_finger_25_points_over_it_scrolls_down() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(565.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(scrolling.is_scrolling());
    assert_eq!(to_hundredths(scrolling.advance(0.5)), 75.0);
}

#[test]
fn above_the_keyboard_a_finger_15_points_over_it_scrolls_nothing() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(555.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(!scrolling.is_scrolling());
}

#[test]
fn the_speed_grows_with_the_time_held_in_steps_of_each_refresh() {
    assert_eq!(
        distances_by_half_second(HANDLE_EDGE_RULES, 873.0, SEEN, 6),
        [75.0, 105.0, 150.0, 210.0, 270.0, 300.0]
    );
}

#[test]
fn after_two_and_a_half_seconds_it_keeps_600_points_a_second() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(3.0);

    assert_eq!(to_hundredths(scrolling.advance(4.0)), 600.0);
}

#[test]
fn a_finger_23_points_past_the_bottom_of_what_is_seen_scrolls_nothing() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(863.0, SEEN, 0.0);

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}

#[test]
fn a_finger_moved_within_the_band_keeps_its_time_held() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(866.0, SEEN, 0.0);
    scrolling.advance(0.5);
    scrolling.finger_at(872.0, SEEN, 0.5);

    assert_eq!(to_hundredths(scrolling.advance(1.0)), 105.0);
}

#[test]
fn a_finger_that_leaves_the_band_and_comes_back_starts_slow_again() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.advance(2.0);
    scrolling.finger_at(500.0, SEEN, 2.0);
    scrolling.finger_at(870.0, SEEN, 2.0);

    assert_eq!(to_hundredths(scrolling.advance(2.5)), 75.0);
}

#[test]
fn a_lifted_finger_scrolls_nothing() {
    let mut scrolling = EdgeScrolling::new(HANDLE_EDGE_RULES);
    scrolling.finger_at(870.0, SEEN, 0.0);
    scrolling.finger_lifted();

    assert!(!scrolling.is_scrolling());
    assert_eq!(scrolling.advance(1.0), 0.0);
}

#[test]
fn a_floating_caret_13_points_above_the_keyboard_scrolls_down() {
    let mut scrolling = EdgeScrolling::new(FLOATING_CARET_EDGE_RULES);
    scrolling.finger_at(527.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(scrolling.is_scrolling());
}

#[test]
fn a_floating_caret_15_points_below_the_status_bar_scrolls_up() {
    let mut scrolling = EdgeScrolling::new(FLOATING_CARET_EDGE_RULES);
    scrolling.finger_at(77.0, SEEN, 0.0);

    assert!(scrolling.is_scrolling());
    assert!(scrolling.advance(0.1) < 0.0);
}

#[test]
fn a_floating_caret_in_the_middle_of_the_text_shown_scrolls_nothing() {
    let mut scrolling = EdgeScrolling::new(FLOATING_CARET_EDGE_RULES);
    scrolling.finger_at(300.0, SEEN_ABOVE_KEYBOARD, 0.0);

    assert!(!scrolling.is_scrolling());
}

#[test]
fn a_floating_caret_held_at_the_bottom_scrolls_down_at_a_speed_a_person_can_follow() {
    assert_eq!(
        distances_by_half_second(FLOATING_CARET_EDGE_RULES, 560.0, SEEN_ABOVE_KEYBOARD, 8),
        [75.0, 105.0, 150.0, 210.0, 270.0, 300.0, 300.0, 300.0]
    );
}

#[test]
fn a_floating_caret_held_at_the_top_scrolls_up_as_fast_as_at_the_bottom() {
    assert_eq!(
        distances_by_half_second(FLOATING_CARET_EDGE_RULES, 40.0, SEEN, 8),
        [
            -75.0, -105.0, -150.0, -210.0, -270.0, -300.0, -300.0, -300.0
        ]
    );
}

const SHEET: SheetArea = SheetArea {
    size: Size::new(375.0, 234.0),
    covered: Insets::new(0.0, 0.0, 34.0, 0.0),
};

const fn region_in_sheet(top: f32, height: f32) -> Rect {
    Rect::new(
        SheetArea::in_app_area_coordinates(Point::new(0.0, top)),
        Size::new(375.0, height),
    )
}

#[test]
fn a_scroller_that_fills_the_sheet_is_seen_down_to_what_is_covered_at_its_foot() {
    let seen = SeenSpan::of_sheet_scroller(region_in_sheet(0.0, 234.0), SHEET);

    assert_eq!(
        seen,
        SeenSpan {
            top: 0.0,
            bottom: 200.0
        }
    );
}

#[test]
fn a_scroller_in_the_sheet_is_seen_down_to_the_keyboard_counted_from_its_own_top() {
    let under_a_keyboard = SheetArea {
        covered: Insets::new(0.0, 0.0, 84.0, 0.0),
        ..SHEET
    };
    let seen = SeenSpan::of_sheet_scroller(region_in_sheet(40.0, 194.0), under_a_keyboard);

    assert_eq!(
        seen,
        SeenSpan {
            top: 0.0,
            bottom: 110.0
        }
    );
}

#[test]
fn a_short_scroller_in_the_sheet_is_seen_down_to_its_own_foot() {
    let seen = SeenSpan::of_sheet_scroller(region_in_sheet(40.0, 60.0), SHEET);

    assert_eq!(
        seen,
        SeenSpan {
            top: 0.0,
            bottom: 60.0
        }
    );
}
