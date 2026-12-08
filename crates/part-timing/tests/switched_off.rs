use part_timing::{take_timed_parts, time_part, time_part_and_its_steps, time_step};

#[test]
fn with_the_switch_off_a_part_runs_and_no_part_is_recorded() {
    let answer = time_part("stamp_values", || time_part("notebook_view", || 42));

    assert_eq!(answer, 42);
    assert_eq!(take_timed_parts(), Vec::new());
}

#[test]
fn with_the_switch_off_a_part_and_its_steps_run_and_none_is_recorded() {
    let answer = time_part_and_its_steps("toolbar", || time_step("toolbar bar", || 42));

    assert_eq!(answer, 42);
    assert_eq!(take_timed_parts(), Vec::new());
}
