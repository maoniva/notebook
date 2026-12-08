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

const TOOLBAR_ROOT_VIEW: &str = "toolbar";

#[derive(Debug, PartialEq, Eq)]
struct ToolbarVisit {
    pass: Option<&'static str>,
    views: Vec<&'static str>,
}

fn visit(pass: &'static str, views: &[&'static str]) -> ToolbarVisit {
    ToolbarVisit {
        pass: Some(pass),
        views: views.to_vec(),
    }
}

fn toolbar_visits(parts: Vec<TimedPart>) -> Vec<ToolbarVisit> {
    let mut toolbar_visits: Vec<ToolbarVisit> = Vec::new();
    let mut visited: Vec<&'static str> = Vec::new();
    for timed in parts {
        let inside_a_visit = timed.inside.is_some_and(|inside| visited.contains(&inside));
        if timed.name == TOOLBAR_ROOT_VIEW && !inside_a_visit {
            toolbar_visits.push(ToolbarVisit {
                pass: timed.inside,
                views: vec![timed.name],
            });
            visited = vec![timed.name];
        } else if inside_a_visit && let Some(visit) = toolbar_visits.last_mut() {
            visit.views.push(timed.name);
            visited.push(timed.name);
        } else {
            visited.clear();
        }
    }
    toolbar_visits
}

#[test]
fn a_typing_frame_with_the_toolbar_hidden_visits_its_seven_views_in_each_pass_of_layout_and_drawing()
 {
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
    let toolbar_views = [
        "toolbar",
        "toolbar animation",
        "toolbar rows",
        "toolbar bar",
        "toolbar menu",
        "paste control slot",
        "shown when",
    ];
    assert_eq!(
        toolbar_visits(take_timed_parts()),
        [
            visit("view_tree_update", &toolbar_views),
            visit("layout", &toolbar_views),
            visit("view_tree_update", &toolbar_views),
            visit("layout", &toolbar_views),
            visit("display_list", &toolbar_views),
        ]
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
            part("drain_requests", None, 3),
            part("written_text_input", Some("drain_requests"), 1),
        ]
    );
}
