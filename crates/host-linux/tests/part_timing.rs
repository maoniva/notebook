use std::time::Duration;

use host_contract::{HostEventKind, HostRequest, HostTime, Key, TextInputRequest};
use host_linux::{KeyPress, SurfaceSize, WindowHost};
use host_test_apps::{ControlsApp, ControlsPage, DocumentApp};
use part_timing::{TimedPart, take_timed_parts};

const SURFACE: SurfaceSize = SurfaceSize {
    width: 800,
    height: 600,
    scale_factor: 1.0,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn part(name: &'static str, inside: Option<&'static str>, millis: u64) -> TimedPart {
    TimedPart {
        name,
        inside,
        took: Duration::from_millis(millis),
    }
}

fn letter_n() -> KeyPress {
    KeyPress {
        key: Key::Character("n".to_owned()),
        text: Some("n".to_owned()),
        repeat: false,
    }
}

fn views_page_with_its_start_taken() -> WindowHost<ControlsApp> {
    let host = WindowHost::new(ControlsApp::new(ControlsPage::Views), SURFACE, at(0));
    let _parts_of_the_start = take_timed_parts();
    host
}

#[test]
fn a_key_press_and_its_frame_time_the_host_s_parts_apart_and_beside_the_kit_s() {
    let mut host = views_page_with_its_start_taken();
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);

    host.press_key(letter_n(), at(10));
    host.frame(at(20));

    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 5),
            part("route_event", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("take_app_requests", None, 3),
            part("drain_requests", Some("take_app_requests"), 1),
            part("pass_thread_wakes", None, 1),
            part("advance_leaves_and_scrollers", None, 5),
            part("advance_leaves", Some("advance_leaves_and_scrollers"), 1),
            part("advance_scrollers", Some("advance_leaves_and_scrollers"), 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("start_focus", None, 1),
            part("follow_text_input", None, 1),
            part("tell_views_followers_and_end_stale_focus_wait", None, 1),
            part("show_focus", None, 1),
            part("display_list", None, 1),
            part("gather_drawn_again", None, 1),
            part("check_frame", None, 1),
            part("want_frame_unless_still", None, 1),
            part("keep_frame_copy", None, 1),
            part("take_app_requests", None, 3),
            part("drain_requests", Some("take_app_requests"), 1),
            part("pass_thread_wakes", None, 1),
        ]
    );
}

#[test]
fn a_take_of_the_app_s_requests_that_ends_composing_is_one_part() {
    let mut host = WindowHost::new(
        DocumentApp::holding("ab", (2, 2)).responding(|kind| match kind {
            HostEventKind::Key(_) => vec![HostRequest::TextInput(TextInputRequest::EndComposing)],
            _ => Vec::new(),
        }),
        SURFACE,
        at(0),
    );
    let _parts_of_the_start = take_timed_parts();
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);

    host.press_key(letter_n(), at(10));

    assert_eq!(
        take_timed_parts(),
        [
            part("take_app_requests", None, 1),
            part("pass_thread_wakes", None, 1),
        ]
    );
}

#[test]
fn a_typed_letter_the_kit_ignores_is_typed_over_the_selection_as_one_part_before_the_take_of_the_app_s_requests()
 {
    let mut host = WindowHost::new(ControlsApp::new(ControlsPage::Field), SURFACE, at(0));
    host.frame(at(5));
    let _parts_of_the_start = take_timed_parts();
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);

    host.press_key(letter_n(), at(10));

    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 5),
            part("route_event", Some("apply_key"), 1),
            part("stamp_values", Some("apply_key"), 1),
            part("take_app_requests", None, 5),
            part("drain_requests", Some("take_app_requests"), 3),
            part("text_input_changes", Some("drain_requests"), 1),
            part("pass_thread_wakes", None, 1),
            part("type_over_selection", None, 1),
            part("take_app_requests", None, 13),
            part("drain_requests", Some("take_app_requests"), 11),
            part("written_text_input", Some("drain_requests"), 7),
            part("stamp_values", Some("written_text_input"), 1),
            part("layout", Some("written_text_input"), 3),
            part("view_tree_update", Some("layout"), 1),
            part("text_input_changes", Some("drain_requests"), 1),
        ]
    );
}
