use std::time::Duration;

use host_contract::{KeyState, ModifierKey, Modifiers};
use part_timing::{
    TimedPart, part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts,
};

use crate::support::{
    WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, character_key, open_small_library, type_key,
};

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
fn each_stamp_of_a_typed_key_times_drawing_the_notebook_view_apart() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(character_key("n", Modifiers::NONE, KeyState::Pressed));
    host.send_key(character_key("n", Modifiers::NONE, KeyState::Released));
    host.refresh();

    let the_stamp_inside_apply_key = [
        part(STAMP_VALUES, Some("apply_key"), 3),
        inside_the_stamp("draw_notebook_view_when_due"),
    ];
    let a_stamp_outside_apply_key = [
        part(STAMP_VALUES, None, 3),
        inside_the_stamp("draw_notebook_view_when_due"),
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

fn names_of_parts_inside(inside: &str, parts: &[TimedPart]) -> Vec<&'static str> {
    parts
        .iter()
        .filter(|part| part.inside == Some(inside))
        .map(|part| part.name)
        .collect()
}

#[test]
fn a_frame_after_a_typed_key_lays_out_no_run_of_blocks_when_storage_sent_nothing() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    host.send_key(character_key("n", Modifiers::NONE, KeyState::Pressed));
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_before_the_frame = take_timed_parts();

    host.refresh();

    let parts = take_timed_parts();
    assert!(names_of_parts_inside("advance_frame", &parts).contains(&"load_around_viewport"));
    assert_eq!(
        names_of_parts_inside("load_around_viewport", &parts),
        Vec::<&str>::new()
    );
}

fn menu_bar_is_made_in(parts: &[TimedPart]) -> bool {
    parts.iter().any(|part| part.name == "make_menu_bar")
}

#[test]
fn the_menu_bar_is_made_as_a_key_starts_an_undo_step_and_as_a_sidebar_opens_and_not_as_a_key_joins_the_step()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    type_key(&mut host, "n", Modifiers::NONE);
    let made_as_a_key_starts_a_step = menu_bar_is_made_in(&take_timed_parts());
    type_key(&mut host, "o", Modifiers::NONE);
    let made_as_a_key_joins_the_step = menu_bar_is_made_in(&take_timed_parts());
    type_key(&mut host, "1", Modifiers::NONE.with(ModifierKey::Control));
    let made_as_a_sidebar_opens = menu_bar_is_made_in(&take_timed_parts());

    assert_eq!(
        (
            made_as_a_key_starts_a_step,
            made_as_a_key_joins_the_step,
            made_as_a_sidebar_opens
        ),
        (true, false, true)
    );
}

const TOOLBAR_ROOT_VIEW: &str = "toolbar views";

#[test]
fn a_typing_frame_with_the_toolbar_hidden_visits_none_of_its_views_in_layout_or_drawing() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(character_key("n", Modifiers::NONE, KeyState::Pressed));
    host.send_key(character_key("n", Modifiers::NONE, KeyState::Released));
    host.refresh();

    assert_eq!(
        host.app().drawn_toolbar(),
        None,
        "the toolbar must be hidden for this count"
    );
    let walks_and_toolbar_visits: Vec<&str> = take_timed_parts()
        .into_iter()
        .map(|timed| timed.name)
        .filter(|name| ["layout", "display_list", TOOLBAR_ROOT_VIEW].contains(name))
        .collect();
    assert_eq!(
        walks_and_toolbar_visits,
        ["layout", "layout", "display_list"]
    );
}

const FIRST_STEP_OF_TYPING_OVER_A_RANGE: &str = "read_selection_and_find_positions";

#[test]
fn typing_a_letter_over_the_selection_times_its_three_steps_apart_between_the_key_and_the_requests_drained_after_it()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(character_key("n", Modifiers::NONE, KeyState::Pressed));

    let parts_of_the_key = take_timed_parts();
    let top_level_parts_of_the_key_in_order: Vec<&str> = parts_of_the_key
        .iter()
        .filter(|timed| timed.inside.is_none())
        .map(|timed| timed.name)
        .collect();
    assert_eq!(
        top_level_parts_of_the_key_in_order,
        [
            "apply_key",
            "drain_requests",
            FIRST_STEP_OF_TYPING_OVER_A_RANGE,
            "wait_for_storage",
            "apply_typed_text",
            "drain_requests",
        ]
    );
    let from_the_first_step: Vec<TimedPart> = parts_of_the_key
        .into_iter()
        .skip_while(|timed| timed.name != FIRST_STEP_OF_TYPING_OVER_A_RANGE)
        .collect();
    assert_eq!(
        from_the_first_step,
        [
            part(FIRST_STEP_OF_TYPING_OVER_A_RANGE, None, 1),
            part("wait_for_storage", None, 1),
            part("apply_typed_text", None, 1),
            part("drain_requests", None, 5),
            part("written_text_input", Some("drain_requests"), 1),
            part("make_menu_bar", Some("drain_requests"), 1),
        ]
    );
}
