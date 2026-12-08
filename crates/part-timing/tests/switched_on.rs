use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use part_timing::{TimedPart, set_part_timing_clock, take_timed_parts, time_part};

thread_local! {
    static MILLISECONDS_READ: Cell<u64> = const { Cell::new(0) };
}

fn clock_a_millisecond_on_each_read() -> Duration {
    let read = MILLISECONDS_READ.get() + 1;
    MILLISECONDS_READ.set(read);
    Duration::from_millis(read)
}

const fn part(name: &'static str, inside: Option<&'static str>, milliseconds: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(milliseconds),
    }
}

#[test]
fn parts_are_recorded_in_the_order_they_started_each_inside_the_part_it_ran_in() {
    set_part_timing_clock(clock_a_millisecond_on_each_read);

    time_part("apply_key", || {});
    time_part("stamp_values", || {
        time_part("notebook_view", || {});
        time_part("notebook_view", || {});
    });
    time_part("layout", || {});

    assert_eq!(
        take_timed_parts(),
        vec![
            part("apply_key", None, 1),
            part("stamp_values", None, 5),
            part("notebook_view", Some("stamp_values"), 1),
            part("notebook_view", Some("stamp_values"), 1),
            part("layout", None, 1),
        ]
    );
}

#[test]
fn taking_the_parts_leaves_none_to_take_until_another_is_timed() {
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    time_part("layout", || {});

    let first = take_timed_parts();
    let second = take_timed_parts();
    time_part("display_list", || {});

    assert_eq!(first, vec![part("layout", None, 1)]);
    assert_eq!(second, Vec::new());
    assert_eq!(take_timed_parts(), vec![part("display_list", None, 1)]);
}

#[test]
fn a_part_returns_what_it_ran() {
    set_part_timing_clock(clock_a_millisecond_on_each_read);

    assert_eq!(time_part("stamp_values", || "stamped"), "stamped");
}

#[test]
fn taking_the_parts_while_one_runs_takes_only_those_that_ended_and_the_running_one_keeps_its_time()
{
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    time_part("apply_key", || {});

    let taken_while_running = time_part("stamp_values", || {
        let taken = take_timed_parts();
        time_part("notebook_view", || {});
        taken
    });

    assert_eq!(taken_while_running, vec![part("apply_key", None, 1)]);
    assert_eq!(
        take_timed_parts(),
        vec![
            part("stamp_values", None, 3),
            part("notebook_view", Some("stamp_values"), 1),
        ]
    );
}

#[test]
fn a_part_that_panics_is_recorded_and_the_next_part_runs_inside_no_other() {
    set_part_timing_clock(clock_a_millisecond_on_each_read);

    let unwound = catch_unwind(AssertUnwindSafe(|| {
        time_part("stamp_values", || panic!("the stamp fails"));
    }));
    time_part("layout", || {});

    assert!(unwound.is_err());
    assert_eq!(
        take_timed_parts(),
        vec![part("stamp_values", None, 1), part("layout", None, 1)]
    );
}

fn clock_that_panics() -> Duration {
    panic!("the clock fails")
}

#[test]
fn a_part_whose_clock_panics_is_not_recorded_and_the_next_part_runs_inside_no_other() {
    set_part_timing_clock(clock_that_panics);

    let unwound = catch_unwind(AssertUnwindSafe(|| time_part("stamp_values", || {})));
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    time_part("layout", || {});

    assert!(unwound.is_err());
    assert_eq!(take_timed_parts(), vec![part("layout", None, 1)]);
}
