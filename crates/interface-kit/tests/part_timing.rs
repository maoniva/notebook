use std::cell::Cell;
use std::time::Duration;

use host_contract::App;
use part_timing::{TimedPart, set_part_timing_clock, take_timed_parts};

use crate::view_tree::frame_at;
use crate::view_tree::logged_app::{letter, log_view, logged, press_key, started};

thread_local! {
    static CLOCK_READS: Cell<u64> = const { Cell::new(0) };
}

fn clock_a_millisecond_on_each_read() -> Duration {
    let reads = CLOCK_READS.get() + 1;
    CLOCK_READS.set(reads);
    Duration::from_millis(reads)
}

const fn part(name: &'static str, inside: Option<&'static str>, millis: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(millis),
    }
}

#[test]
fn a_key_s_frame_is_timed_part_by_part_with_each_stamp_of_the_values_apart() {
    let mut app = started(log_view, host_contract::Haptics::NotPlayed);
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    let _before_the_key = take_timed_parts();

    press_key(&mut app, 10, letter("n"));
    app.draw_frame(frame_at(20));

    assert_eq!(logged(&app), "App");
    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 5),
            part("stamp_values", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("display_list", None, 1),
        ]
    );
}
