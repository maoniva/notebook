use crate::fixture::Fixture;
use crate::speed::{PROGRAM_STARTED_UNIX_MS, frame};

fn key_pressed(unix_ms: f64, handled_ms: f64) -> String {
    format!(
        "key pressed: since_start_ms={:.3} unix_ms={unix_ms:.3} handled_ms={handled_ms:.3}\n",
        unix_ms - PROGRAM_STARTED_UNIX_MS
    )
}

struct TypedKey {
    arrived_at: f64,
    handled_ms: f64,
    app_ms: f64,
    frames: KeyFrames,
}

#[derive(Clone, Copy)]
struct KeyFrames {
    drawn_before_the_key: u32,
    its_own: bool,
    of_another_animation_after: u32,
}

const ONE_FRAME: KeyFrames = KeyFrames {
    drawn_before_the_key: 0,
    its_own: true,
    of_another_animation_after: 0,
};

fn key_and_frame(log: &mut String, key: &TypedKey) {
    log.push_str(&key_pressed(key.arrived_at, key.handled_ms));
    let mut presented = |unix_ms: f64, app_ms: f64| {
        log.push_str("frame drift: pixels=0\n");
        log.push_str(&frame(1, unix_ms, app_ms, 7.0));
    };
    for number in 0..key.frames.drawn_before_the_key {
        presented(key.arrived_at + 2.0 + f64::from(number), 1.0);
    }
    if key.frames.its_own {
        presented(key.arrived_at + 10.0, key.app_ms);
    }
    for number in 0..key.frames.of_another_animation_after {
        presented(
            5.0f64.mul_add(f64::from(number), key.arrived_at + 20.0),
            1.0,
        );
    }
}

fn typing_log(last_key: KeyFrames) -> String {
    typing_log_with_select_all_keys(
        last_key,
        &(key_pressed(5010.0, 0.1) + &key_pressed(5020.0, 900.0)),
    )
}

fn typing_log_with_select_all_keys(last_key: KeyFrames, select_all_keys: &str) -> String {
    typing_log_with_parts(last_key, select_all_keys, |_| "", "")
}

fn parts_line(frame_number: u32, unix_ms: f64, places_and_times: &str) -> String {
    format!(
        "frame {frame_number} parts: since_start_ms={:.3} unix_ms={unix_ms:.3} {places_and_times}\n",
        unix_ms - PROGRAM_STARTED_UNIX_MS
    )
}

fn typing_log_with_parts(
    last_key: KeyFrames,
    select_all_keys: &str,
    parts_of_key: fn(u32) -> &'static str,
    parts_before_the_keys: &str,
) -> String {
    let mut log = "launch started: unix_ms=1000.000\n".to_owned() + &frame(1, 1050.0, 20.0, 6.0);
    log.push_str("typing started: unix_ms=2000.000 keys=20 milliseconds_apart=50\n");
    if !parts_before_the_keys.is_empty() {
        log.push_str(&frame(1, 2005.0, 1.0, 1.0));
        log.push_str(&parts_line(1, 2005.5, parts_before_the_keys));
    }
    for number in 0..20 {
        let arrived_at = 50.0f64.mul_add(f64::from(number), 2010.0);
        let (handled_ms, app_ms, frames) = match number {
            19 => (2.5, 3.0, last_key),
            18 => (1.0, 2.0, ONE_FRAME),
            _ => (0.5, 1.0, ONE_FRAME),
        };
        key_and_frame(
            &mut log,
            &TypedKey {
                arrived_at,
                handled_ms,
                app_ms,
                frames,
            },
        );
        let parts = parts_of_key(number);
        if !parts.is_empty() {
            log.push_str(&parts_line(1, arrived_at + 10.5, parts));
        }
    }
    log.push_str("typing stopped: unix_ms=3100.000\n");
    log.push_str("select all started: unix_ms=5000.000\n");
    log.push_str(select_all_keys);
    log.push_str(&frame(1, 6220.0, 290.0, 9.0));
    log + "select all stopped: unix_ms=7000.000\n"
}

#[test]
fn the_typing_report_holds_each_key_and_its_frame_to_the_budgets_and_times_select_all() {
    let outcome = Fixture::new("speed_typing")
        .file("logs/typing/typing.log", &typing_log(ONE_FRAME))
        .speed(&["typing", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Typing: 20 keys, 50 ms apart, into the 8,200-block note of the large generated library\n\
         \n\
         | Milliseconds | Median | 95 in 100 within | 99 in 100 within | Slowest |\n\
         |---|---|---|---|---|\n\
         | Handling the key: the edit | 0.50 | 1.00 | 2.50 | 2.50 |\n\
         | The frame's app part: layout and display list | 1.00 | 2.00 | 3.00 | 3.00 |\n\
         | The work for one keystroke | 1.50 | 3.00 | 5.50 | 5.50 |\n\
         | Drawing on the graphics card and presenting | 7.00 | 7.00 | 7.00 | 7.00 |\n\
         | A key press to its frame | 10.00 | 10.00 | 10.00 | 10.00 |\n\
         \n\
         The parts of a typed key were not timed: the log has no parts line, as from a build without part timing\n\
         \n\
         Keys: 20, of which 20 were presented in one frame each\n\
         \n\
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 3 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 20 ms\n\
         \n\
         Select All in the 8,200-block note: 1200.0 ms from the key to its frame, of which handling the key took \
         900.0 ms, the frame's app part 290.0 ms, and drawing it on the graphics card and presenting it 9.0 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_select_all_key_timed_before_its_start_on_another_clock_is_not_its_key() {
    let outcome = Fixture::new("speed_typing_select_all_before")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_select_all_keys(ONE_FRAME, &key_pressed(4999.5, 900.0)),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .ends_with("cannot measure: Select All has no key pressed\n")
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_select_all_key_timed_at_its_start_on_the_same_clock_is_its_key() {
    let outcome = Fixture::new("speed_typing_select_all_at_start")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_select_all_keys(ONE_FRAME, &key_pressed(5000.0, 900.0)),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 20 ms\n\
         \n\
         Select All in the 8,200-block note: 1220.0 ms from the key to its frame, of which handling the key took \
         900.0 ms, the frame's app part 290.0 ms, and drawing it on the graphics card and presenting it 9.0 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn select_all_is_timed_on_the_program_s_own_clock_when_the_wall_clock_steps_back_before_its_frame()
{
    let outcome = Fixture::new("speed_typing_select_all_clock_step")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_select_all_keys(
                ONE_FRAME,
                &(key_pressed(5020.0, 900.0)
                    + "frame 1 presented: since_start_ms=4950.000 unix_ms=4950.000 app_ms=40.000 \
                       draw_ms=5.000\n"),
            ),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 20 ms\n\
         \n\
         Select All in the 8,200-block note: 930.0 ms from the key to its frame, of which handling the key took \
         900.0 ms, the frame's app part 40.0 ms, and drawing it on the graphics card and presenting it 5.0 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn a_key_whose_first_frame_was_drawn_before_it_fails_the_budget_for_a_key_press_to_its_frame() {
    let outcome = Fixture::new("speed_typing_two_frames")
        .file(
            "logs/typing/typing.log",
            &typing_log(KeyFrames {
                drawn_before_the_key: 1,
                ..ONE_FRAME
            }),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "Keys: 20, of which 19 were presented in one frame each\n\
         \n\
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 3 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, 1 of them not in one frame, over the budget of 99 \
         in 100 within 20 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_key_presented_in_no_frame_counts_as_over_the_budget() {
    let outcome = Fixture::new("speed_typing_no_frame")
        .file(
            "logs/typing/typing.log",
            &typing_log(KeyFrames {
                its_own: false,
                ..ONE_FRAME
            }),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "A key press to its frame: 99 in 100 within inf ms, 1 of them not in one frame, over the budget of 99 in \
         100 within 20 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_key_keeps_its_own_frame_when_the_wall_clock_steps_back_between_them() {
    let log = typing_log(ONE_FRAME).replace(
        "since_start_ms=1970.000 unix_ms=2970.000",
        "since_start_ms=1970.000 unix_ms=1970.000",
    );
    let outcome = Fixture::new("speed_typing_clock_step")
        .file("logs/typing/typing.log", &log)
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| A key press to its frame | 10.00 | 10.00 | 10.00 | 10.00 |\n\
         \n\
         The parts of a typed key were not timed: the log has no parts line, as from a build without part timing\n\
         \n\
         Keys: 20, of which 20 were presented in one frame each\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn the_frames_of_another_animation_after_a_key_s_own_frame_are_not_the_key_s() {
    let outcome = Fixture::new("speed_typing_frames_after")
        .file(
            "logs/typing/typing.log",
            &typing_log(KeyFrames {
                of_another_animation_after: 2,
                ..ONE_FRAME
            }),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "Keys: 20, of which 20 were presented in one frame each\n\
         \n\
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 3 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 20 ms\n"
    ));
    assert!(outcome.succeeded);
}

const PARTS_OF_A_KEY: &str = "apply_key_ms=0.400 apply_key/stamp_values_ms=0.100 \
                              stamp_values/draw_notebook_view_when_due_ms=0.040 apply_key/layout_ms=0.150 \
                              layout/view_tree_update_ms=0.120 stamp_values_ms=0.050 \
                              stamp_values/draw_notebook_view_when_due_ms=0.030 layout_ms=0.200 \
                              layout/view_tree_update_ms=0.080 display_list_ms=0.300";

const PARTS_OF_TWO_KEYS: &str = "apply_key_ms=0.600 apply_key/stamp_values_ms=0.200 apply_key_ms=0.900 \
                                 apply_key/stamp_values_ms=0.300 stamp_values_ms=0.060 stamp_values_ms=0.070 \
                                 stamp_values/notebook_view_ms=0.010 layout_ms=0.500 \
                                 layout/view_tree_update_ms=0.100 display_list_ms=0.700";

fn typing_log_with_timed_parts() -> String {
    typing_log_with_parts(
        ONE_FRAME,
        &(key_pressed(5020.0, 900.0)
            + &frame(1, 6220.0, 290.0, 9.0)
            + &parts_line(
                1,
                6220.5,
                "apply_key_ms=1075.000 stamp_values_ms=50.000 display_list_ms=90.000",
            )),
        |number| match number {
            18 => "",
            19 => PARTS_OF_TWO_KEYS,
            _ => PARTS_OF_A_KEY,
        },
        "stamp_values_ms=9.000 layout_ms=9.000 display_list_ms=9.000",
    )
}

#[test]
fn the_typing_report_gives_each_part_of_a_typed_key_under_the_run_of_its_parent_and_its_stamps() {
    let outcome = Fixture::new("speed_typing_parts")
        .file("logs/typing/typing.log", &typing_log_with_timed_parts())
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| A key press to its frame | 10.00 | 10.00 | 10.00 | 10.00 |\n\
         \n\
         | Parts of a typed key, milliseconds | Median | 95 in 100 within |\n\
         |---|---|---|\n\
         | apply_key | 0.400 | 0.600 |\n\
         | stamp_values inside apply_key | 0.100 | 0.200 |\n\
         | draw_notebook_view_when_due inside stamp_values inside apply_key | 0.040 | 0.040 |\n\
         | layout inside apply_key | 0.150 | 0.150 |\n\
         | view_tree_update inside layout inside apply_key | 0.120 | 0.120 |\n\
         | stamp_values | 0.050 | 0.050 |\n\
         | draw_notebook_view_when_due inside stamp_values | 0.030 | 0.030 |\n\
         | notebook_view inside stamp_values | 0.000 | 0.000 |\n\
         | layout | 0.200 | 0.200 |\n\
         | view_tree_update inside layout | 0.080 | 0.080 |\n\
         | display_list | 0.300 | 0.300 |\n\
         \n\
         Each is the sum of a part's runs for one key, or 0 when it did not run, and holds the parts inside it; the \
         parts of a frame after its last apply_key go to that key. Keys with timed parts: 20. Stamps per key: \
         median 2.0, 95 in 100 within 2\n\
         \n\
         Keys: 20, of which 20 were presented in one frame each\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn a_log_whose_parts_lines_while_typing_hold_no_key_says_the_parts_of_a_typed_key_were_not_timed() {
    let outcome = Fixture::new("speed_typing_parts_of_no_key")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_parts(
                ONE_FRAME,
                &(key_pressed(5010.0, 0.1) + &key_pressed(5020.0, 900.0)),
                |_| "stamp_values_ms=0.050 layout_ms=0.200",
                "",
            ),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| A key press to its frame | 10.00 | 10.00 | 10.00 | 10.00 |\n\
         \n\
         The parts of a typed key were not timed: the log has parts lines, but none written while typing holds an \
         apply_key\n\
         \n\
         Keys: 20, of which 20 were presented in one frame each\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn a_parts_line_written_at_the_moment_typing_stopped_counts_as_typed() {
    let log = typing_log_with_parts(
        ONE_FRAME,
        &(key_pressed(5010.0, 0.1) + &key_pressed(5020.0, 900.0)),
        |_| "",
        "",
    )
    .replace(
        "typing stopped: unix_ms=3100.000\n",
        &(parts_line(1, 3100.0, "apply_key_ms=0.400") + "typing stopped: unix_ms=3100.000\n"),
    );
    let outcome = Fixture::new("speed_typing_parts_at_the_stop")
        .file("logs/typing/typing.log", &log)
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains("| apply_key | 0.400 | 0.400 |\n"));
    assert!(outcome.output.contains("Keys with timed parts: 1."));
}

#[test]
fn the_typing_report_gives_the_host_s_parts_of_a_key_and_its_frame_beside_the_kit_s() {
    let outcome = Fixture::new("speed_typing_host_parts")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_parts(
                ONE_FRAME,
                &(key_pressed(5010.0, 0.1) + &key_pressed(5020.0, 900.0)),
                |_| {
                    "apply_key_ms=0.400 take_app_requests_ms=0.200 take_app_requests/drain_requests_ms=0.150 \
                     pass_thread_wakes_ms=0.010 after_events_ms=0.050 stamp_values_ms=0.050 \
                     take_app_requests_ms=0.020 take_app_requests/drain_requests_ms=0.010 \
                     pass_thread_wakes_ms=0.005"
                },
                "",
            ),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| Parts of a typed key, milliseconds | Median | 95 in 100 within |\n\
         |---|---|---|\n\
         | apply_key | 0.400 | 0.400 |\n\
         | take_app_requests | 0.220 | 0.220 |\n\
         | drain_requests inside take_app_requests | 0.160 | 0.160 |\n\
         | pass_thread_wakes | 0.015 | 0.015 |\n\
         | after_events | 0.050 | 0.050 |\n\
         | stamp_values | 0.050 | 0.050 |\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn the_typing_report_gives_typing_over_the_selection_and_the_shell_s_steps_inside_it() {
    let outcome = Fixture::new("speed_typing_type_over_selection")
        .file(
            "logs/typing/typing.log",
            &typing_log_with_parts(
                ONE_FRAME,
                &(key_pressed(5010.0, 0.1) + &key_pressed(5020.0, 900.0)),
                |_| {
                    "apply_key_ms=0.400 type_over_selection_ms=1.400 \
                     type_over_selection/read_selection_and_find_positions_ms=0.100 \
                     type_over_selection/wait_for_storage_ms=0.200 type_over_selection/apply_typed_text_ms=1.000 \
                     apply_typed_text/stamp_values_ms=0.300 take_app_requests_ms=0.200"
                },
                "",
            ),
        )
        .speed(&["typing", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| Parts of a typed key, milliseconds | Median | 95 in 100 within |\n\
         |---|---|---|\n\
         | apply_key | 0.400 | 0.400 |\n\
         | type_over_selection | 1.400 | 1.400 |\n\
         | read_selection_and_find_positions inside type_over_selection | 0.100 | 0.100 |\n\
         | wait_for_storage inside type_over_selection | 0.200 | 0.200 |\n\
         | apply_typed_text inside type_over_selection | 1.000 | 1.000 |\n\
         | stamp_values inside apply_typed_text inside type_over_selection | 0.300 | 0.300 |\n\
         | take_app_requests | 0.200 | 0.200 |\n"
    ));
    assert!(outcome.succeeded);
}
