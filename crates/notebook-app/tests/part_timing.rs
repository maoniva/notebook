use std::time::Duration;

use host_contract::{KeyState, Modifiers};
use part_timing::{
    TimedPart, part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts,
};

use crate::support::{WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, character_key, open_small_library};

const STAMP_VALUES: &str = "stamp_values";

const fn part(name: &'static str, inside: Option<&'static str>, millis: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(millis),
    }
}

const fn inside_the_stamp(name: &'static str) -> TimedPart {
    part(name, Some(STAMP_VALUES), 1)
}

fn stamps_and_the_parts_inside_them(parts: Vec<TimedPart>) -> Vec<TimedPart> {
    parts
        .into_iter()
        .filter(|part| part.name == STAMP_VALUES || part.inside == Some(STAMP_VALUES))
        .collect()
}

#[test]
fn each_stamp_of_a_typed_key_times_drawing_the_notebook_view_and_each_value_built_to_be_compared_apart()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(character_key("n", Modifiers::NONE, KeyState::Pressed));
    host.send_key(character_key("n", Modifiers::NONE, KeyState::Released));
    host.refresh();

    let the_stamp_inside_apply_key = [
        part(STAMP_VALUES, Some("apply_key"), 21),
        inside_the_stamp("draw_notebook_view_when_due"),
        inside_the_stamp("composition"),
        inside_the_stamp("search_text"),
        inside_the_stamp("note_list_look"),
        inside_the_stamp("info_sidebar_notes"),
        inside_the_stamp("toolbar_descriptions"),
        inside_the_stamp("notebook_view_described"),
        inside_the_stamp("new_note_control_described"),
        inside_the_stamp("sidebars_described"),
        inside_the_stamp("info_sidebar_described"),
    ];
    let a_stamp_outside_apply_key = [
        part(STAMP_VALUES, None, 21),
        inside_the_stamp("draw_notebook_view_when_due"),
        inside_the_stamp("composition"),
        inside_the_stamp("search_text"),
        inside_the_stamp("note_list_look"),
        inside_the_stamp("info_sidebar_notes"),
        inside_the_stamp("toolbar_descriptions"),
        inside_the_stamp("notebook_view_described"),
        inside_the_stamp("new_note_control_described"),
        inside_the_stamp("sidebars_described"),
        inside_the_stamp("info_sidebar_described"),
    ];
    assert_eq!(
        stamps_and_the_parts_inside_them(take_timed_parts()),
        [
            the_stamp_inside_apply_key,
            a_stamp_outside_apply_key,
            a_stamp_outside_apply_key
        ]
        .concat()
    );
}
