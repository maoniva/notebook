use part_timing::{take_timed_parts, time_part};

#[test]
fn with_the_switch_off_a_part_runs_and_no_part_is_recorded() {
    let answer = time_part("stamp_values", || time_part("notebook_view", || 42));

    assert_eq!(answer, 42);
    assert_eq!(take_timed_parts(), Vec::new());
}
