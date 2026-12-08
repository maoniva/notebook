use std::time::Duration;

use host_contract::{Key, KeyEvent, KeyState, Modifiers};
use part_timing::{
    TimedPart, part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts,
};

use crate::support::{WINDOW_SHOWING_THE_LAST_TWO_BLOCKS, open_small_library};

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
fn each_stamp_of_a_typed_key_times_drawing_the_notebook_view_apart_from_the_rest_of_the_stamp() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(key_n(KeyState::Pressed));
    host.send_key(key_n(KeyState::Released));
    host.refresh();

    assert_eq!(
        toolbar_visits_apart(take_timed_parts()).1,
        [
            part("apply_key", None, 5),
            part("stamp_values", Some("apply_key"), 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("stamp_values", None, 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("layout", None, 31),
            part("view_tree_update", Some("layout"), 15),
            part("stamp_values", None, 3),
            part("draw_notebook_view_when_due", Some("stamp_values"), 1),
            part("layout", None, 31),
            part("view_tree_update", Some("layout"), 15),
            part("display_list", None, 15),
        ]
    );
}

const TOOLBAR_VIEWS: &str = "toolbar";

/// Each pass's visit of the toolbar's views, as the part `toolbar` inside the pass with every view inside it timed as
/// a step, apart from the other parts: the name of the pass and the names of the views it visited, the toolbar's
/// first, and the other parts.
fn toolbar_visits_apart(
    parts: Vec<TimedPart>,
) -> (Vec<(Option<&'static str>, Vec<&'static str>)>, Vec<TimedPart>) {
    let mut visits: Vec<(Option<&'static str>, Vec<&'static str>)> = Vec::new();
    let mut other_parts = Vec::new();
    let mut visited_names: Vec<&'static str> = Vec::new();
    for timed in parts {
        let inside_a_visit = timed
            .inside
            .is_some_and(|inside| visited_names.contains(&inside));
        if timed.name == TOOLBAR_VIEWS && !inside_a_visit {
            visits.push((timed.inside, vec![timed.name]));
            visited_names = vec![timed.name];
        } else if inside_a_visit && let Some(visit) = visits.last_mut() {
            visit.1.push(timed.name);
            visited_names.push(timed.name);
        } else {
            visited_names.clear();
            other_parts.push(timed);
        }
    }
    (visits, other_parts)
}

#[test]
fn a_typing_frame_with_the_toolbar_hidden_visits_its_seven_views_in_each_pass_of_layout_and_drawing() {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(key_n(KeyState::Pressed));
    host.send_key(key_n(KeyState::Released));
    host.refresh();

    assert_eq!(host.app().drawn_toolbar(), None);
    let toolbar_views = vec![
        "toolbar",
        "toolbar animation",
        "toolbar rows",
        "toolbar bar",
        "toolbar menu",
        "paste control slot",
        "shown when",
    ];
    assert_eq!(
        toolbar_visits_apart(take_timed_parts()).0,
        [
            (Some("view_tree_update"), toolbar_views.clone()),
            (Some("layout"), toolbar_views.clone()),
            (Some("view_tree_update"), toolbar_views.clone()),
            (Some("layout"), toolbar_views.clone()),
            (Some("display_list"), toolbar_views),
        ]
    );
}
