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
        toolbar_visits_apart(take_timed_parts()).other_parts,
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

const TOOLBAR_ROOT_VIEW: &str = "toolbar";

#[derive(Debug, PartialEq, Eq)]
struct ToolbarVisit {
    pass: Option<&'static str>,
    views: Vec<&'static str>,
}

struct PartsAndToolbarVisits {
    toolbar_visits: Vec<ToolbarVisit>,
    other_parts: Vec<TimedPart>,
}

fn visit(pass: &'static str, views: &[&'static str]) -> ToolbarVisit {
    ToolbarVisit {
        pass: Some(pass),
        views: views.to_vec(),
    }
}

fn toolbar_visits_apart(parts: Vec<TimedPart>) -> PartsAndToolbarVisits {
    let mut toolbar_visits: Vec<ToolbarVisit> = Vec::new();
    let mut other_parts = Vec::new();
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
            other_parts.push(timed);
        }
    }
    PartsAndToolbarVisits {
        toolbar_visits,
        other_parts,
    }
}

#[test]
fn a_typing_frame_with_the_toolbar_hidden_visits_its_seven_views_in_each_pass_of_layout_and_drawing()
 {
    let (mut host, _library_folder) = open_small_library(WINDOW_SHOWING_THE_LAST_TWO_BLOCKS);
    host.refresh();
    set_part_timing_clock(part_timing_clock_counting_reads);
    let _parts_of_the_start = take_timed_parts();

    host.send_key(key_n(KeyState::Pressed));
    host.send_key(key_n(KeyState::Released));
    host.refresh();

    assert_eq!(
        host.app().drawn_toolbar(),
        None,
        "the toolbar's views are visited while it is not drawn"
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
        toolbar_visits_apart(take_timed_parts()).toolbar_visits,
        [
            visit("view_tree_update", &toolbar_views),
            visit("layout", &toolbar_views),
            visit("view_tree_update", &toolbar_views),
            visit("layout", &toolbar_views),
            visit("display_list", &toolbar_views),
        ]
    );
}
