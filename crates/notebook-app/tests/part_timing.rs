use std::time::Duration;

use geometry::Size;
use host_contract::{Key, KeyEvent, KeyState, Modifiers};
use part_timing::{
    TimedPart, part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts,
};

use crate::support::open_small_library;

const WINDOW_SHOWING_THE_LAST_TWO_BLOCKS: Size = Size::new(480.0, 496.0);

const fn part(name: &'static str, inside: Option<&'static str>, millis: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(millis),
    }
}

fn key_n(state: KeyState) -> KeyEvent {
    KeyEvent {
        key: Key::Character("n".to_owned()),
        state,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: Some("n".to_owned()),
    }
}

#[test]
fn a_typed_key_s_stamps_each_time_drawing_the_notebook_view_apart_from_the_rest_of_the_stamp() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(key_n(KeyState::Pressed));
    host.send_key(key_n(KeyState::Released));
    host.refresh();

    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 5),
            part("stamp_values", Some("apply_key"), 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("stamp_values", None, 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("stamp_values", None, 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("display_list", None, 1),
        ]
    );
}
