use std::time::Duration;

use part_timing::{set_part_timing_clock, take_timed_parts, time_part};

fn clock_that_must_not_be_read() -> Duration {
    panic!("with part timing off, no clock is read")
}

#[test]
fn with_the_switch_off_a_part_runs_and_nothing_is_timed_or_recorded() {
    set_part_timing_clock(clock_that_must_not_be_read);

    let answer = time_part("stamp_values", || time_part("notebook_view", || 42));

    assert_eq!(answer, 42);
    assert_eq!(take_timed_parts(), Vec::new());
}
