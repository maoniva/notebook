use std::time::Duration;

use notebook_view::ScrollSpeed;

const VIEWPORT_HEIGHT: u32 = 800;

fn scrolled_in_50_ms(distance: i64) -> ScrollSpeed {
    let mut speed = ScrollSpeed::default();
    speed.follow(Duration::from_millis(1000), 0);
    speed.follow(Duration::from_millis(1050), distance);
    speed
}

#[test]
fn a_screen_more_is_read_ahead_on_the_side_the_viewport_scrolls_to_once_it_scrolls_a_screen_in_a_tenth_of_a_second()
 {
    let slow = scrolled_in_50_ms(399);
    let fast = scrolled_in_50_ms(400);
    let fast_up = scrolled_in_50_ms(-400);

    assert_eq!(slow.screens_ahead(VIEWPORT_HEIGHT, true), 1);
    assert_eq!(fast.screens_ahead(VIEWPORT_HEIGHT, true), 2);
    assert_eq!(fast.screens_ahead(VIEWPORT_HEIGHT, false), 1);
    assert_eq!(fast_up.screens_ahead(VIEWPORT_HEIGHT, false), 2);
}

#[test]
fn frames_older_than_a_tenth_of_a_second_count_for_nothing() {
    let mut speed = scrolled_in_50_ms(4000);

    speed.follow(Duration::from_millis(1151), 4000);

    assert_eq!(speed.screens_ahead(VIEWPORT_HEIGHT, true), 1);
}
