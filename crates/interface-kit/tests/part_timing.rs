use std::cell::Cell;
use std::time::Duration;

use host_contract::{App, Haptics, HostEventKind, KeyEvent, KeyState, Modifiers};
use interface_kit::{View, column};
use part_timing::{TimedPart, set_part_timing_clock, take_timed_parts};

use crate::view_tree::logged_app::{
    Log, Logged, Values, letter, log_view, logged, press_key, started,
};
use crate::view_tree::{at, frame_at, sized};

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
    let mut app = started(log_view, Haptics::NotPlayed);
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

#[expect(
    clippy::cast_precision_loss,
    reason = "a log of a few entries is far below where f32 loses whole numbers"
)]
fn widened_by_the_log(log: &Log) -> interface_kit::Style {
    sized(10.0 + log.len() as f32, 10.0)
}

fn log_widening_a_view(values: &Values) -> View<Logged> {
    column((
        log_view(values),
        column(()).style_from(values.log, widened_by_the_log),
    ))
}

#[test]
fn a_key_that_changes_what_layout_reads_is_laid_out_inside_applying_the_key_and_again_in_its_frame()
{
    let mut app = started(log_widening_a_view, Haptics::NotPlayed);
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    let _before_the_key = take_timed_parts();

    press_key(&mut app, 10, letter("n"));
    app.draw_frame(frame_at(20));

    assert_eq!(logged(&app), "App");
    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 9),
            part("stamp_values", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("layout", Some("apply_key"), 3),
            part("view_tree_update", Some("layout"), 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("display_list", None, 1),
        ]
    );
}

#[test]
fn a_key_s_release_is_not_timed_as_applying_a_key() {
    let mut app = started(log_view, Haptics::NotPlayed);
    set_part_timing_clock(clock_a_millisecond_on_each_read);
    let _before_the_release = take_timed_parts();

    app.handle_event(at(
        10,
        HostEventKind::Key(KeyEvent {
            key: letter("x"),
            state: KeyState::Released,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));

    assert_eq!(take_timed_parts(), [part("stamp_values", None, 1)]);
}
