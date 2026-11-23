use std::fmt::Write as _;

use crate::fixture::Fixture;

const BUDGETS: &str = "# Architecture

## Speed budgets

| What | Budget |
|---|---|
| The work for one keystroke: edit, layout and display list | 95 in 100 within 4 ms |
| A key press to its frame | 99 in 100 within 16.7 ms, each in one frame |
| Drift while scrolling | 0 pixels: no block moves except by the scroll itself |
| Paper in place of blocks while scrolling fast | 0 frames |
| The app's part of a frame while scrolling fast | 8 ms |
| Saving 3 unsaved blocks | 95 in 100 within 5 ms |
| Writing a remote change of one slice | 95 in 100 within 4 ms |
| The work for one keystroke while a pull is applied | 95 in 100 within 3 ms |
| Saving while a pull is applied | 95 in 100 within 3 ms |
| Taking in the sync engine's messages while a pull is applied | 95 in 100 within 10 ms |
| Scrolling the note list | 99 in 100 within 2 ms |
| Going to a note from the note list | 95 in 100 within 12 ms |
| Switching notebooks | 95 in 100 within 50 ms |
| Searching | 95 in 100 within 50 ms |
| Cold open on Linux, the first launch after an install: median, from process start to the first presented frame | 500 ms |
| Cold open on Linux, the first launch on a library file: median under Xvfb, from process start to the first presented frame | 60 ms |
| Cold open on Linux, a later launch: median under Xvfb, from process start to the first presented frame | 50 ms |
| Cold open on Linux after a reboot, with the page cache dropped: median under Xvfb | 120 ms |
| Scrolling fast through 200 notes | at most 1 frame in 100 over 16.7 ms |
| Reading one screen of blocks from storage | 95 in 100 within 3 ms |

## Build speed
";

fn launch_log(start: f64, frame: f64, app: f64) -> String {
    format!(
        "launch started: unix_ms={start:.3}\n\
         program started: since_start_ms=0.000 unix_ms={:.3}\n\
         app made: since_start_ms=2.000 unix_ms={:.3}\n\
         event loop made: since_start_ms=15.000 unix_ms={:.3}\n\
         window opened: since_start_ms=16.000 unix_ms={:.3}\n\
         frame 1 presented: since_start_ms=0.000 unix_ms={:.3} app_ms={app:.3} draw_ms=6.000\n",
        start + 5.0,
        start + 7.0,
        start + 20.0,
        start + 21.0,
        start + frame,
    )
}

fn cold_open_logs(name: &str, later_frame: f64) -> Fixture {
    Fixture::new(name)
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/cold-open/first-launch-1.log",
            &launch_log(1000.0, 50.0, 20.0),
        )
        .file(
            "logs/cold-open/first-launch-2.log",
            &launch_log(2000.0, 54.0, 22.0),
        )
        .file(
            "logs/cold-open/first-launch-3.log",
            &launch_log(3000.0, 52.0, 21.0),
        )
        .file(
            "logs/cold-open/later-launch-1.log",
            &launch_log(4000.0, later_frame, 6.0),
        )
        .file(
            "logs/cold-open/after-reboot-1.log",
            &launch_log(5000.0, 90.0, 8.0),
        )
        .file(
            "logs/cold-open/after-install-1.log",
            &launch_log(6000.0, 400.0, 10.0),
        )
}

#[test]
fn the_cold_open_report_gives_the_median_of_each_step_and_each_total_against_its_budget() {
    let outcome = cold_open_logs("speed_cold_open", 40.0).speed(&["cold-open", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Cold open: the median of each step, in milliseconds\n\
         \n\
         | Step | After an install | First launch | Later launch | After a reboot |\n\
         |---|---|---|---|---|\n\
         | Start to main | 5.0 | 5.0 | 5.0 | 5.0 |\n\
         | Opening the library file and making the app | 2.0 | 2.0 | 2.0 | 2.0 |\n\
         | Event loop | 13.0 | 13.0 | 13.0 | 13.0 |\n\
         | Window | 1.0 | 1.0 | 1.0 | 1.0 |\n\
         | Until the first frame starts | 363.0 | 4.0 | 7.0 | 55.0 |\n\
         | First frame: the app, with the launch read | 10.0 | 21.0 | 6.0 | 8.0 |\n\
         | First frame: drawing on the graphics card and presenting | 6.0 | 6.0 | 6.0 | 6.0 |\n\
         | **Total** (fastest to slowest) | **400.0** (400.0 to 400.0) | **52.0** (50.0 to 54.0) | **40.0** (40.0 to 40.0) | **90.0** (90.0 to 90.0) |\n\
         | Launches | 1 | 3 | 1 | 1 |\n\
         \n\
         Cold open on Linux, the first launch after an install: 400.0 ms, within 500 ms\n\
         Cold open on Linux, the first launch on a library file: 52.0 ms, within 60 ms\n\
         Cold open on Linux, a later launch: 40.0 ms, within 50 ms\n\
         Cold open on Linux after a reboot, with the page cache dropped: 90.0 ms, within 120 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_cold_open_over_its_budget_fails_naming_the_budget() {
    let outcome =
        cold_open_logs("speed_cold_open_over", 51.5).speed(&["cold-open", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Cold open on Linux, the first launch on a library file: 52.0 ms, within 60 ms\n\
         Cold open on Linux, a later launch: 51.5 ms, over the budget of 50 ms\n\
         Cold open on Linux after a reboot, with the page cache dropped: 90.0 ms, within 120 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_budget_missing_from_the_architecture_document_stops_the_report() {
    let outcome = cold_open_logs("speed_budget_missing", 40.0)
        .file(
            "docs/architecture.md",
            &BUDGETS.replace(
                "| Cold open on Linux, a later launch",
                "| Cold open, a later launch",
            ),
        )
        .speed(&["cold-open", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "cannot measure: docs/architecture.md has no row starting \"Cold open on Linux, a later launch\" \
         under \"## Speed budgets\"\n"
    ));
    assert!(!outcome.succeeded);
}

fn frame(number: u32, unix_ms: f64, app_ms: f64, draw_ms: f64) -> String {
    format!(
        "frame {number} presented: since_start_ms=0.000 unix_ms={unix_ms:.3} app_ms={app_ms:.3} \
         draw_ms={draw_ms:.3}\n"
    )
}

fn scrolling_log(slow_frame_ms: f64, reached_start: u8) -> String {
    let mut log = "launch started: unix_ms=1000.000\n".to_owned() + &frame(1, 1050.0, 20.0, 6.0);
    log.push_str("wheel started: unix_ms=2000.000\n");
    for number in 2..=200 {
        let (app_ms, draw_ms) = if number % 50 == 0 {
            (6.0, slow_frame_ms - 3.0)
        } else {
            (1.0, 9.0)
        };
        log.push_str(&frame(
            number,
            20.0f64.mul_add(f64::from(number), 2000.0),
            app_ms,
            draw_ms,
        ));
    }
    log + &format!("wheel stopped: unix_ms=7000.000 clicks=600 reached_start={reached_start}\n")
}

fn scrolling_log_with_drift(slow_frame_ms: f64, drift_pixels: &[u32]) -> String {
    scrolling_log_with_paper(slow_frame_ms, drift_pixels, &vec![0; drift_pixels.len()])
}

fn scrolling_log_with_paper(
    slow_frame_ms: f64,
    drift_pixels: &[u32],
    paper_pixels: &[u32],
) -> String {
    let mut log = String::new();
    for pixels in drift_pixels {
        writeln!(log, "frame drift: pixels={pixels}").unwrap();
    }
    for pixels in paper_pixels {
        writeln!(log, "frame paper in place of blocks: pixels={pixels}").unwrap();
    }
    log + &scrolling_log(slow_frame_ms, 1)
}

#[test]
fn the_scrolling_report_counts_the_frames_over_the_budget_s_time_after_the_wheel_starts() {
    let outcome = Fixture::new("speed_scrolling")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(15.0, &[0, 0, 0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Scrolling: 600 clicks of the wheel, 4 ms apart, from the end of the notebook to its start\n\
         \n\
         | Milliseconds | Median | 99 in 100 within | Slowest |\n\
         |---|---|---|---|\n\
         | Frame | 10.0 | 18.0 | 18.0 |\n\
         | The app, with any wait for storage | 1.0 | 6.0 | 6.0 |\n\
         | Drawing on the graphics card and presenting | 9.0 | 12.0 | 12.0 |\n\
         \n\
         Frames: 199, of which 4 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 4 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 2.01 frames in 100 over 16.7 ms, over the budget of 1 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 3 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 3 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 8 ms\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn scrolling_within_the_budget_passes() {
    let outcome = Fixture::new("speed_scrolling_within")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(13.0, &[0, 0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 0 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 0 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 0.00 frames in 100 over 16.7 ms, within 1 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 2 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 2 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 8 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn scrolling_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_scrolling_over")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(16.8, &[0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 4 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 4 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 2.01 frames in 100 over 16.7 ms, over the budget of 1 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 1 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 1 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 8 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_block_that_drifts_while_scrolling_fails_the_drift_budget() {
    let outcome = Fixture::new("speed_scrolling_drift")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(13.0, &[0, 3, 0, 12]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Scrolling fast through 200 notes: 0.00 frames in 100 over 16.7 ms, within 1 in 100\n\
         Drift while scrolling: 12 pixels at most, in 2 of 4 frames, over the budget of 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 4 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 8 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_frame_that_draws_paper_in_place_of_blocks_while_scrolling_fails_its_budget() {
    let outcome = Fixture::new("speed_scrolling_paper")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_paper(13.0, &[0, 0], &[0, 120, 0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Drift while scrolling: 0 pixels at most, in 0 of 2 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 1 of 3 frames, 120 pixels at most, over the budget of 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 8 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn scrolling_with_no_drift_in_its_log_is_not_reported() {
    let outcome = Fixture::new("speed_scrolling_no_drift")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/scrolling/scrolling.log", &scrolling_log(13.0, 1))
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .ends_with("/logs/scrolling/scrolling.log has no line \"frame drift\"\n")
    );
    assert!(!outcome.succeeded);
}

#[test]
fn scrolling_that_never_reached_the_start_of_the_notebook_is_not_reported() {
    let outcome = Fixture::new("speed_scrolling_short")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/scrolling/scrolling.log", &scrolling_log(14.0, 0))
        .speed(&["scrolling", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "cannot measure: 600 clicks of the wheel did not reach the start of the notebook\n"
    );
    assert!(!outcome.succeeded);
}

fn reading_log(launch_read_ms: f64, slowest_ms: f64) -> String {
    let mut log = format!("open: ms=1.500\nlaunch read: ms={launch_read_ms:.3} blocks=37\n");
    for number in 1..=20 {
        let ms = match number {
            20 => slowest_ms,
            19 => 0.9,
            _ => 0.01f64.mul_add(f64::from(number), 0.1),
        };
        writeln!(log, "screen read: ms={ms:.3} blocks=36").unwrap();
    }
    log
}

#[test]
fn the_reading_report_holds_the_screen_reads_of_both_launches_to_the_budget() {
    let outcome = Fixture::new("speed_reading")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/reading/first-launch.log", &reading_log(15.0, 4.0))
        .file("logs/reading/later-launch.log", &reading_log(0.9, 3.5))
        .speed(&["reading", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Reading: the large generated library on the storage thread, in milliseconds\n\
         \n\
         | Launch | Open | Launch read | Screen reads | Median | 95 in 100 within | Slowest |\n\
         |---|---|---|---|---|---|---|\n\
         | First launch | 1.5 | 15.0 | 20 | 0.21 | 0.90 | 4.00 |\n\
         | Later launch | 1.5 | 0.9 | 20 | 0.21 | 0.90 | 3.50 |\n\
         \n\
         Reading one screen of blocks from storage: 95 in 100 within 0.90 ms, within 3 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn reading_over_its_budget_fails_naming_the_budget() {
    let slow_later_launch =
        reading_log(0.9, 3.5).replace("screen read: ms=0.900", "screen read: ms=3.200");
    let outcome = Fixture::new("speed_reading_over")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/reading/first-launch.log", &reading_log(15.0, 4.0))
        .file("logs/reading/later-launch.log", &slow_later_launch)
        .speed(&["reading", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| Later launch | 1.5 | 0.9 | 20 | 0.21 | 3.20 | 3.50 |\n\
         \n\
         Reading one screen of blocks from storage: 95 in 100 within 3.20 ms, over the budget of 3 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn speed_with_an_unknown_measurement_lists_the_measurements() {
    let outcome = Fixture::new("speed_unknown").speed(&["drawing"]);

    assert_eq!(
        outcome.output,
        "there is no measurement named drawing\n\
         \n\
         usage: cargo xtask speed [measurement...] [--logs <folder>]\n\
         \n\
         Without --logs, it builds the programs, measures and keeps the logs under \
         /var/tmp/notebook-rust/speed/<worktree>/<measurement>.\n\
         With --logs, it reports the logs already in <folder>/<measurement>.\n\
         \n\
         measurements:\n  \
         cold-open  launches the program on the large generated library, from process start to the first frame\n  \
         scrolling  turns the wheel fast from the end of the large generated library to its start, with the info \
         sidebar open\n  \
         reading    reads the large generated library on the storage thread, one screen of blocks at a time\n  \
         typing     types into the 8,200-block note of the large generated library with both sidebars open, \
         then selects all of it\n  \
         toolbar    formats a word of the 8,200-block note with the toolbar shown over it, and again with it hidden\n  \
         saving     saves 3 unsaved blocks of the 8,200-block note of the large generated library, 100 times\n  \
         slice-writing applies remote changes of 4, 8, 16 and 32 changed blocks of the 8,200-block note on the \
         storage thread, 100 of each\n  \
         saving-while-pulling types and saves in the 8,200-block note on the test host while the sync engine pulls \
         and applies another device's library of 20,152 records\n  \
         note-list  scrolls the note list of the large generated library and goes to notes from it\n  \
         notebooks  switches between the large generated library's notebook and a second one\n  \
         search     types searches into the notes sidebar's search field over the large generated library\n"
    );
    assert!(!outcome.succeeded);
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
    writeln!(
        log,
        "key pressed: since_start_ms=0.000 unix_ms={:.3} handled_ms={:.3}",
        key.arrived_at, key.handled_ms
    )
    .unwrap();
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
    let mut log = "launch started: unix_ms=1000.000\n".to_owned() + &frame(1, 1050.0, 20.0, 6.0);
    log.push_str("typing started: unix_ms=2000.000 keys=20 milliseconds_apart=50\n");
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
    }
    log.push_str("typing stopped: unix_ms=3100.000\n");
    log.push_str("select all started: unix_ms=5000.000\n");
    log.push_str("key pressed: since_start_ms=0.000 unix_ms=5010.000 handled_ms=0.100\n");
    log.push_str("key pressed: since_start_ms=0.000 unix_ms=5020.000 handled_ms=900.000\n");
    log.push_str(&frame(1, 6220.0, 290.0, 9.0));
    log + "select all stopped: unix_ms=7000.000\n"
}

#[test]
fn the_typing_report_holds_each_key_and_its_frame_to_the_budgets_and_times_select_all() {
    let outcome = Fixture::new("speed_typing")
        .file("docs/architecture.md", BUDGETS)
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
         Keys: 20, of which 20 were presented in one frame each\n\
         \n\
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 4 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 16.7 ms\n\
         \n\
         Select All in the 8,200-block note: 1200.0 ms from the key to its frame, of which handling the key took \
         900.0 ms, the frame's app part 290.0 ms, and drawing it on the graphics card and presenting it 9.0 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_key_whose_first_frame_was_drawn_before_it_fails_the_budget_for_a_key_press_to_its_frame() {
    let outcome = Fixture::new("speed_typing_two_frames")
        .file("docs/architecture.md", BUDGETS)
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
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 4 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, 1 of them not in one frame, over the budget of 99 \
         in 100 within 16.7 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_key_presented_in_no_frame_counts_as_over_the_budget() {
    let outcome = Fixture::new("speed_typing_no_frame")
        .file("docs/architecture.md", BUDGETS)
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
         100 within 16.7 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn the_frames_of_another_animation_after_a_key_s_own_frame_are_not_the_key_s() {
    let outcome = Fixture::new("speed_typing_frames_after")
        .file("docs/architecture.md", BUDGETS)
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
         The work for one keystroke: 95 in 100 within 3.00 ms, within 95 in 100 within 4 ms\n\
         A key press to its frame: 99 in 100 within 10.00 ms, each in one frame, within 99 in 100 within 16.7 ms\n"
    ));
    assert!(outcome.succeeded);
}

fn saving_log(first_ms: f64, slow_ms: f64) -> String {
    let mut log = String::new();
    for number in 1..=20 {
        let ms = match number {
            1 => first_ms,
            20 => slow_ms,
            _ => 0.01f64.mul_add(f64::from(number), 0.5),
        };
        writeln!(log, "save: ms={ms:.3} blocks=3").unwrap();
    }
    log
}

#[test]
fn the_saving_report_holds_the_saves_to_the_budget() {
    let outcome = Fixture::new("speed_saving")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/saving/saving.log", &saving_log(2.0, 4.0))
        .speed(&["saving", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Saving: 3 unsaved blocks of the 8,200-block note at a time, with the viewport anchor, waiting for storage \
         to answer, in milliseconds\n\
         \n\
         | Saves | First | Median | 95 in 100 within | Slowest |\n\
         |---|---|---|---|---|\n\
         | 20 | 2.00 | 0.61 | 2.00 | 4.00 |\n\
         \n\
         Saving 3 unsaved blocks: 95 in 100 within 2.00 ms, within 5 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn saving_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_saving_over")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/saving/saving.log", &saving_log(5.5, 6.0))
        .speed(&["saving", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| 20 | 5.50 | 0.61 | 5.50 | 6.00 |\n\
         \n\
         Saving 3 unsaved blocks: 95 in 100 within 5.50 ms, over the budget of 5 ms\n"
    ));
    assert!(!outcome.succeeded);
}

fn slice_writing_log(eight_blocks_ms: f64) -> String {
    let mut log = String::from("budgeted slice: blocks=8\n");
    for (blocks, base_ms) in [(4, 1.0), (8, eight_blocks_ms)] {
        for number in 1..=20 {
            let ms = if number == 20 {
                9.0
            } else {
                0.01f64.mul_add(f64::from(number), base_ms)
            };
            writeln!(log, "slice: ms={ms:.3} blocks={blocks}").unwrap();
        }
    }
    log
}

#[test]
fn the_slice_writing_report_holds_the_slice_size_to_the_budget() {
    let outcome = Fixture::new("speed_slice_writing")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/slice-writing/slice-writing.log",
            &slice_writing_log(2.0),
        )
        .speed(&["slice-writing", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Writing a remote change: one ApplyRemoteChange of changed blocks of the 8,200-block note with the sync \
         engine's receipt, on the storage thread, waiting for its reply, in milliseconds; the slice size is 8\n\
         \n\
         | Blocks | Changes | First | Median | 95 in 100 within | Slowest |\n\
         |---|---|---|---|---|---|\n\
         | 4 | 20 | 1.01 | 1.10 | 1.19 | 9.00 |\n\
         | 8 | 20 | 2.01 | 2.10 | 2.19 | 9.00 |\n\
         \n\
         Writing a remote change of one slice: 95 in 100 within 2.19 ms, within 4 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn the_slice_writing_report_fails_when_the_slice_size_is_over_the_budget() {
    let outcome = Fixture::new("speed_slice_writing_over")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/slice-writing/slice-writing.log",
            &slice_writing_log(4.0),
        )
        .speed(&["slice-writing", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| 8 | 20 | 4.01 | 4.11 | 4.19 | 9.00 |\n\
         \n\
         Writing a remote change of one slice: 95 in 100 within 4.19 ms, over the budget of 4 ms\n"
    ));
    assert!(!outcome.succeeded);
}

fn note_list_log(slowest_go_ms: f64) -> String {
    let mut log = String::new();
    for number in 1..=10 {
        writeln!(
            log,
            "note list frame: ms={:.3}",
            0.1f64.mul_add(f64::from(number), 0.5)
        )
        .unwrap();
    }
    for number in 1..=4 {
        let ms = if number == 4 {
            slowest_go_ms
        } else {
            f64::from(number) + 3.0
        };
        writeln!(log, "go to note: ms={ms:.3}").unwrap();
    }
    log
}

#[test]
fn the_note_list_report_holds_scrolling_and_going_to_a_note_to_their_budgets() {
    let outcome = Fixture::new("speed_note_list")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/note-list/note-list.log", &note_list_log(7.0))
        .speed(&["note-list", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| note list frame | 10 | 1.05 | 1.50 | 1.50 |\n\
         | go to note | 4 | 5.50 | 7.00 | 7.00 |\n"
    ));
    assert!(outcome.output.ends_with(
        "Scrolling the note list: 99 in 100 within 1.50 ms, within 99 in 100 within 2 ms\n\
         Going to a note from the note list: 95 in 100 within 7.00 ms, within 95 in 100 within 12 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn going_to_a_note_over_its_budget_fails() {
    let outcome = Fixture::new("speed_note_list_over")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/note-list/note-list.log", &note_list_log(20.0))
        .speed(&["note-list", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Going to a note from the note list: 95 in 100 within 20.00 ms, over the budget of 95 in 100 within 12 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn the_notebooks_report_holds_switching_notebooks_to_its_budget() {
    let log = ["switch notebook: ms=7.000\nswitch notebook: ms=30.000\n"; 10].concat();
    let outcome = Fixture::new("speed_notebooks")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/notebooks/notebook-switching.log", &log)
        .speed(&["notebooks", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| switch notebook | 20 | 18.50 | 30.00 | 30.00 |\n")
    );
    assert!(outcome.output.ends_with(
        "Switching notebooks: 95 in 100 within 30.00 ms, within 95 in 100 within 50 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn the_search_report_holds_each_letter_typed_to_its_budget() {
    let log = ["search letter: ms=4.000\nsearch letter: ms=60.000\n"; 10].concat();
    let outcome = Fixture::new("speed_search")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/search/search.log", &log)
        .speed(&["search", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| search letter | 20 | 32.00 | 60.00 | 60.00 |\n")
    );
    assert!(outcome.output.ends_with(
        "Searching: 95 in 100 within 60.00 ms, over the budget of 95 in 100 within 50 ms\n"
    ));
    assert!(!outcome.succeeded);
}

fn pulling_log(slowest_save_ms: f64) -> String {
    let mut log = String::new();
    for number in 1..=20 {
        let ms = 0.01f64.mul_add(f64::from(number), 1.0);
        writeln!(log, "key: ms={ms:.3}").unwrap();
        writeln!(log, "taking in: ms={:.3} messages=2", ms + 1.0).unwrap();
        let save = if number >= 19 { slowest_save_ms } else { ms };
        writeln!(log, "save: ms={save:.3}").unwrap();
    }
    log.push_str("part work ReadForMerge: ms=1.500 records=16\npulled: notebooks=2 blocks=40150\n");
    log
}

#[test]
fn the_report_of_saving_while_pulling_holds_keys_saves_and_taking_in_to_their_budgets() {
    let outcome = Fixture::new("speed_pulling")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/saving-while-pulling/saving-while-pulling.log",
            &pulling_log(2.5),
        )
        .speed(&["saving-while-pulling", "--logs", "logs"]);

    assert!(
        outcome.output.ends_with(
            "| What | Times | Median | Budget's share within | Slowest |\n\
             |---|---|---|---|---|\n\
             | key | 20 | 1.10 | 1.19 | 1.20 |\n\
             | save | 20 | 1.10 | 2.50 | 2.50 |\n\
             | taking in | 20 | 2.10 | 2.19 | 2.20 |\n\
             \n\
             The work for one keystroke while a pull is applied: 95 in 100 within 1.19 ms, within 95 in 100 within 3 ms\n\
             Saving while a pull is applied: 95 in 100 within 2.50 ms, within 95 in 100 within 3 ms\n\
             Taking in the sync engine's messages while a pull is applied: 95 in 100 within 2.19 ms, within 95 in 100 \
             within 10 ms\n"
        ),
        "{}",
        outcome.output
    );
    assert!(outcome.output.contains("holding 40150 blocks after"));
    assert!(outcome.succeeded);
}

#[test]
fn a_save_over_its_budget_while_pulling_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_pulling_over")
        .file("docs/architecture.md", BUDGETS)
        .file(
            "logs/saving-while-pulling/saving-while-pulling.log",
            &pulling_log(40.0),
        )
        .speed(&["saving-while-pulling", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "Saving while a pull is applied: 95 in 100 within 40.00 ms, over the budget of 95 in 100 within 3 ms\n"
    ));
    assert!(!outcome.succeeded);
}
