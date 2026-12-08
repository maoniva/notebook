use std::cell::Cell;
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

    time_part("applying the key", || {});
    time_part("stamp_values", || {
        time_part("notebook_view", || {});
        time_part("notebook_view", || {});
    });
    time_part("layout", || {});

    assert_eq!(
        take_timed_parts(),
        vec![
            part("applying the key", None, 1),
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
    time_part("display list", || {});

    assert_eq!(first, vec![part("layout", None, 1)]);
    assert_eq!(second, Vec::new());
    assert_eq!(take_timed_parts(), vec![part("display list", None, 1)]);
}

#[test]
fn a_part_returns_what_it_ran() {
    set_part_timing_clock(clock_a_millisecond_on_each_read);

    assert_eq!(time_part("stamp_values", || "stamped"), "stamped");
}
