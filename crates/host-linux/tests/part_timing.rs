use std::time::Duration;

use host_contract::{HostTime, Key};
use host_linux::{KeyPress, SurfaceSize, WindowHost};
use host_test_apps::{ControlsApp, ControlsPage};
use part_timing::take_timed_parts;

const SURFACE: SurfaceSize = SurfaceSize {
    width: 800,
    height: 600,
    scale_factor: 1.0,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

#[cfg(feature = "part-timing")]
const fn part(
    name: &'static str,
    inside: Option<&'static str>,
    millis: u64,
) -> part_timing::TimedPart {
    part_timing::TimedPart {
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

#[cfg(feature = "part-timing")]
#[test]
fn a_key_press_and_its_frame_time_the_host_s_parts_apart_and_beside_the_kit_s() {
    let mut host = views_page_with_its_start_taken();
    part_timing::set_part_timing_clock(part_timing::part_timing_clock_counting_reads);

    host.press_key(letter_n(), at(10));
    host.frame(at(20));

    assert_eq!(
        take_timed_parts(),
        [
            part("apply_key", None, 3),
            part("stamp_values", Some("apply_key"), 1),
            part("take_app_requests", None, 3),
            part("drain_requests", Some("take_app_requests"), 1),
            part("pass_thread_wakes", None, 1),
            part("advance_wrapped_and_scrollers", None, 1),
            part("stamp_values", None, 1),
            part("layout", None, 3),
            part("view_tree_update", Some("layout"), 1),
            part("start_focus", None, 1),
            part("follow_text_input", None, 1),
            part("tell_wrapped_of_views_and_end_stale_focus_wait", None, 1),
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

#[cfg(not(feature = "part-timing"))]
#[test]
fn a_key_press_and_its_frame_time_no_part_with_part_timing_switched_off() {
    let mut host = views_page_with_its_start_taken();

    host.press_key(letter_n(), at(10));
    host.frame(at(20));

    assert_eq!(take_timed_parts(), []);
}
