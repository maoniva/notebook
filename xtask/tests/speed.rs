use std::fmt::Write as _;

use crate::fixture::Fixture;

pub fn launch_log(start: f64, frame: f64, app: f64) -> String {
    format!(
        "launch started: unix_ms={start:.3}\n\
         program started: since_start_ms=0.000 unix_ms={:.3}\n\
         app made: since_start_ms=2.000 unix_ms={:.3}\n\
         event loop made: since_start_ms=15.000 unix_ms={:.3}\n\
         window opened: since_start_ms=16.000 unix_ms={:.3}\n\
         frame 1 presented: since_start_ms={:.3} unix_ms={:.3} app_ms={app:.3} draw_ms=6.000\n",
        start + 5.0,
        start + 7.0,
        start + 20.0,
        start + 21.0,
        frame - 5.0,
        start + frame,
    )
}

fn cold_open_logs(name: &str, later_frame: f64) -> Fixture {
    Fixture::new(name)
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
            &launch_log(6000.0, 160.0, 10.0),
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
         | Until the first frame starts | 123.0 | 4.0 | 7.0 | 55.0 |\n\
         | First frame: the app, with the launch read | 10.0 | 21.0 | 6.0 | 8.0 |\n\
         | First frame: drawing on the graphics card and presenting | 6.0 | 6.0 | 6.0 | 6.0 |\n\
         | **Total** (fastest to slowest) | **160.0** (160.0 to 160.0) | **52.0** (50.0 to 54.0) | **40.0** (40.0 to 40.0) | **90.0** (90.0 to 90.0) |\n\
         | Launches | 1 | 3 | 1 | 1 |\n\
         \n\
         Cold open on Linux, the first launch after an install: 160.0 ms, within 175 ms\n\
         Cold open on Linux, the first launch on a library file: 52.0 ms, within 125 ms\n\
         Cold open on Linux, a later launch: 40.0 ms, within 120 ms\n\
         Cold open on Linux after a reboot, with the page cache dropped: 90.0 ms, within 240 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn the_cold_open_s_steps_inside_the_program_hold_when_the_wall_clock_steps_during_a_launch() {
    let outcome = cold_open_logs("speed_cold_open_clock_step", 40.0)
        .file(
            "logs/cold-open/later-launch-1.log",
            "launch started: unix_ms=4000.000\n\
             program started: since_start_ms=0.000 unix_ms=4005.000\n\
             app made: since_start_ms=2.000 unix_ms=4007.000\n\
             event loop made: since_start_ms=15.000 unix_ms=5020.000\n\
             window opened: since_start_ms=16.000 unix_ms=5021.000\n\
             frame 1 presented: since_start_ms=35.000 unix_ms=5040.000 app_ms=6.000 draw_ms=6.000\n",
        )
        .speed(&["cold-open", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| Opening the library file and making the app | 2.0 | 2.0 | 2.0 | 2.0 |\n\
         | Event loop | 13.0 | 13.0 | 13.0 | 13.0 |\n\
         | Window | 1.0 | 1.0 | 1.0 | 1.0 |\n\
         | Until the first frame starts | 123.0 | 4.0 | 7.0 | 55.0 |\n"
    ));
}

#[test]
fn a_cold_open_over_its_budget_fails_naming_the_budget() {
    let outcome =
        cold_open_logs("speed_cold_open_over", 151.5).speed(&["cold-open", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Cold open on Linux, the first launch on a library file: 52.0 ms, within 125 ms\n\
         Cold open on Linux, a later launch: 151.5 ms, over the budget of 120 ms\n\
         Cold open on Linux after a reboot, with the page cache dropped: 90.0 ms, within 240 ms\n"
    ));
    assert!(!outcome.succeeded);
}

pub const PROGRAM_STARTED_UNIX_MS: f64 = 1000.0;

pub fn frame(number: u32, unix_ms: f64, app_ms: f64, draw_ms: f64) -> String {
    format!(
        "frame {number} presented: since_start_ms={:.3} unix_ms={unix_ms:.3} app_ms={app_ms:.3} \
         draw_ms={draw_ms:.3}\n",
        unix_ms - PROGRAM_STARTED_UNIX_MS
    )
}

fn scrolling_log(slow_frame_ms: f64, slow_every: u32, reached_start: u8) -> String {
    let mut log = "launch started: unix_ms=1000.000\n".to_owned() + &frame(1, 1050.0, 20.0, 6.0);
    log.push_str("wheel started: unix_ms=2000.000\n");
    for number in 2..=200 {
        let (app_ms, draw_ms) = if number % slow_every == 0 {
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

fn drift_and_paper(drift_pixels: &[u32], paper_pixels: &[u32]) -> String {
    let mut log = String::new();
    for pixels in drift_pixels {
        writeln!(log, "frame drift: pixels={pixels}").unwrap();
    }
    for pixels in paper_pixels {
        writeln!(log, "frame paper in place of blocks: pixels={pixels}").unwrap();
    }
    log
}

fn scrolling_log_with_paper(
    slow_frame_ms: f64,
    drift_pixels: &[u32],
    paper_pixels: &[u32],
) -> String {
    drift_and_paper(drift_pixels, paper_pixels) + &scrolling_log(slow_frame_ms, 50, 1)
}

#[test]
fn the_scrolling_report_counts_the_frames_over_the_budget_s_time_after_the_wheel_starts() {
    let outcome = Fixture::new("speed_scrolling")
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
         Scrolling fast through 200 notes: 2.01 frames in 100 over 16.7 ms, within 5 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 3 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 3 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 18 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn scrolling_within_the_budget_passes() {
    let outcome = Fixture::new("speed_scrolling_within")
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(13.0, &[0, 0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 0 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 0 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 0.00 frames in 100 over 16.7 ms, within 5 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 2 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 2 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 18 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn scrolling_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_scrolling_over")
        .file(
            "logs/scrolling/scrolling.log",
            &(drift_and_paper(&[0], &[0]) + &scrolling_log(16.8, 5, 1)),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 40 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 40, with a median of 6.0 ms, and 40 of them took over 16.7 \
         ms\n\
         \n\
         Scrolling fast through 200 notes: 20.10 frames in 100 over 16.7 ms, over the budget of 5 in 100\n\
         Drift while scrolling: 0 pixels at most, in 0 of 1 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 1 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 18 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_block_that_drifts_while_scrolling_fails_the_drift_budget() {
    let outcome = Fixture::new("speed_scrolling_drift")
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_drift(13.0, &[0, 3, 0, 12]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Scrolling fast through 200 notes: 0.00 frames in 100 over 16.7 ms, within 5 in 100\n\
         Drift while scrolling: 12 pixels at most, in 2 of 4 frames, over the budget of 0 pixels\n\
         Paper in place of blocks while scrolling fast: 0 of 4 frames, 0 pixels at most, within 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 18 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_frame_that_draws_paper_in_place_of_blocks_while_scrolling_fails_its_budget() {
    let outcome = Fixture::new("speed_scrolling_paper")
        .file(
            "logs/scrolling/scrolling.log",
            &scrolling_log_with_paper(13.0, &[0, 0], &[0, 120, 0]),
        )
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Drift while scrolling: 0 pixels at most, in 0 of 2 frames, within 0 pixels\n\
         Paper in place of blocks while scrolling fast: 1 of 3 frames, 120 pixels at most, over the budget of 0 frames\n\
         The app's part of a frame while scrolling fast: 6.0 ms at the longest, within 18 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn scrolling_with_no_drift_in_its_log_is_not_reported() {
    let outcome = Fixture::new("speed_scrolling_no_drift")
        .file("logs/scrolling/scrolling.log", &scrolling_log(13.0, 50, 1))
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
        .file("logs/scrolling/scrolling.log", &scrolling_log(14.0, 50, 0))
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
         Reading one screen of blocks from storage: 95 in 100 within 0.90 ms, within 95 in 100 within 1.3 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn reading_over_its_budget_fails_naming_the_budget() {
    let slow_later_launch =
        reading_log(0.9, 4.5).replace("screen read: ms=0.900", "screen read: ms=4.200");
    let outcome = Fixture::new("speed_reading_over")
        .file("logs/reading/first-launch.log", &reading_log(15.0, 4.8))
        .file("logs/reading/later-launch.log", &slow_later_launch)
        .speed(&["reading", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| Later launch | 1.5 | 0.9 | 20 | 0.21 | 4.20 | 4.50 |\n\
         \n\
         Reading one screen of blocks from storage: 95 in 100 within 4.20 ms, over the budget of 95 in 100 within \
         1.3 ms\n"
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
         Without --logs, it builds the programs, measures and keeps the logs of the last ten runs, each \
         under /var/tmp/notebook-rust/worktrees/<worktree>/speed/<time>-<process>/<measurement>.\n\
         With --logs, it reports the logs already in <folder>/<measurement>, or in a folder of each note \
         order in it.\n\
         \n\
         measurements:\n  \
         cold-open  launches the program on the large generated library, from process start to the first frame\n  \
         scrolling  turns the wheel fast from the end of the large generated library to its start, with the info \
         sidebar open\n  \
         strip-pan  pans the strip of the large generated library, drawn on the graphics card off the screen at an \
         iPhone's size\n  \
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
         layout-settings changes each setting the notes are laid out at in the settings pane, and drags one over the \
         appearance preview, over the large generated library\n  \
         search     types searches into the notes sidebar's search field over the large generated library\n  \
         sidebars   opens and closes the info sidebar and the notes sidebar over the large generated library\n  \
         animation  moves a box on a spring on the kit's animation page of the test app, 40 times\n  \
         unchanged-frame draws frames in which nothing changed over the large generated library with both \
         sidebars open, 1,000 times\n  \
         first-use  launches the program as after an install and again later, each time opening, scrolling, typing \
         and opening each sidebar, in the arrangement for a first use the program keeps\n  \
         first-use-arrangements takes first-use in each arrangement for a first use: nothing, the warm-up, the \
         kept pipelines and both\n"
    );
    assert!(!outcome.succeeded);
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
         Saving 3 unsaved blocks: 95 in 100 within 2.00 ms, within 95 in 100 within 3 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn saving_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_saving_over")
        .file("logs/saving/saving.log", &saving_log(5.5, 6.0))
        .speed(&["saving", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| 20 | 5.50 | 0.61 | 5.50 | 6.00 |\n\
         \n\
         Saving 3 unsaved blocks: 95 in 100 within 5.50 ms, over the budget of 95 in 100 within 3 ms\n"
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
         Writing a remote change of one slice: 95 in 100 within 2.19 ms, within 95 in 100 within 3 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn the_slice_writing_report_fails_when_the_slice_size_is_over_the_budget() {
    let outcome = Fixture::new("speed_slice_writing_over")
        .file(
            "logs/slice-writing/slice-writing.log",
            &slice_writing_log(8.0),
        )
        .speed(&["slice-writing", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "| 8 | 20 | 8.01 | 8.11 | 8.19 | 9.00 |\n\
         \n\
         Writing a remote change of one slice: 95 in 100 within 8.19 ms, over the budget of 95 in 100 within \
         3 ms\n"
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
        .file("logs/note-list/note-list.log", &note_list_log(7.0))
        .speed(&["note-list", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| note list frame | 10 | 1.05 | 1.50 | 1.50 |\n\
         | go to note | 4 | 5.50 | 7.00 | 7.00 |\n"
    ));
    assert!(outcome.output.ends_with(
        "Scrolling the note list: 99 in 100 within 1.50 ms, within 99 in 100 within 1.8 ms\n\
         Going to a note from the note list: 95 in 100 within 7.00 ms, within 95 in 100 within 12 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn going_to_a_note_over_its_budget_fails() {
    let outcome = Fixture::new("speed_note_list_over")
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
        .file("logs/notebooks/notebook-switching.log", &log)
        .speed(&["notebooks", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| switch notebook | 20 | 18.50 | 30.00 | 30.00 |\n")
    );
    assert!(outcome.output.ends_with(
        "Switching notebooks: 95 in 100 within 30.00 ms, within 95 in 100 within 34 ms\n"
    ));
    assert!(outcome.succeeded);
}

fn layout_settings_log(slow_line_height_ms: f64, drag_over_appearance_preview_ms: f64) -> String {
    [
        "font",
        "weight",
        "text width",
        "paragraph spacing",
        "first line indent",
        "list item spacing",
    ]
    .iter()
    .map(|setting| format!("change layout setting {setting}: ms=4.000\n").repeat(20))
    .collect::<String>()
        + &format!(
            "change layout setting line height: ms=5.000\nchange layout setting line height: \
             ms={slow_line_height_ms:.3}\n"
        )
        .repeat(10)
        + &format!("drag over appearance preview: ms={drag_over_appearance_preview_ms:.3}\n")
            .repeat(20)
}

#[test]
fn the_layout_settings_report_holds_each_setting_to_the_budget() {
    let outcome = Fixture::new("speed_layout_settings")
        .file(
            "logs/layout-settings/layout-settings.log",
            &layout_settings_log(7.0, 3.0),
        )
        .speed(&["layout-settings", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| line height | 20 | 6.00 | 7.00 | 7.00 |\n")
    );
    assert!(outcome.output.contains(
        "Changing a setting the notes are laid out at: line height 95 in 100 within 7.00 ms, within 95 in 100 within"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn one_layout_setting_over_the_budget_fails() {
    let outcome = Fixture::new("speed_layout_settings_over")
        .file(
            "logs/layout-settings/layout-settings.log",
            &layout_settings_log(2000.0, 3.0),
        )
        .speed(&["layout-settings", "--logs", "logs"]);

    assert!(!outcome.succeeded);
}

#[test]
fn a_drag_over_the_appearance_preview_is_held_to_a_budget_of_its_own() {
    let outcome = Fixture::new("speed_drag_over_appearance_preview")
        .file(
            "logs/layout-settings/layout-settings.log",
            &layout_settings_log(7.0, 5.0),
        )
        .speed(&["layout-settings", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "Dragging a slider over the appearance preview: line height, over the appearance preview 95 in 100 within \
         5.00 ms, over the budget of 95 in 100 within 4 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn the_search_report_holds_each_letter_typed_to_its_budget() {
    let log = ["search letter: ms=4.000\nsearch letter: ms=60.000\n"; 10].concat();
    let outcome = Fixture::new("speed_search")
        .file("logs/search/search.log", &log)
        .speed(&["search", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| search letter | 20 | 32.00 | 60.00 | 60.00 |\n")
    );
    assert!(outcome.output.ends_with(
        "Searching: 95 in 100 within 60.00 ms, over the budget of 95 in 100 within 37 ms\n"
    ));
    assert!(!outcome.succeeded);
}

fn unchanged_frame_log(slowest_ms: f64) -> String {
    let mut log = "unchanged frame: ms=0.080\n".repeat(18);
    for _ in 0..2 {
        writeln!(log, "unchanged frame: ms={slowest_ms:.3}").unwrap();
    }
    log
}

#[test]
fn the_unchanged_frame_report_holds_a_frame_in_which_nothing_changed_to_its_budget() {
    let outcome = Fixture::new("speed_unchanged_frame")
        .file(
            "logs/unchanged-frame/unchanged-frame.log",
            &unchanged_frame_log(0.15),
        )
        .speed(&["unchanged-frame", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .contains("| unchanged frame | 20 | 0.080 | 0.150 | 0.150 |\n")
    );
    assert!(outcome.output.ends_with(
        "A frame in which nothing changed: 99 in 100 within 0.150 ms, within 99 in 100 within 0.17 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn an_unchanged_frame_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_unchanged_frame_over")
        .file(
            "logs/unchanged-frame/unchanged-frame.log",
            &unchanged_frame_log(0.25),
        )
        .speed(&["unchanged-frame", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "A frame in which nothing changed: 99 in 100 within 0.250 ms, over the budget of 99 in 100 within \
         0.17 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_log_with_no_unchanged_frame_fails_the_budget() {
    let outcome = Fixture::new("speed_unchanged_frame_none")
        .file("logs/unchanged-frame/unchanged-frame.log", "")
        .speed(&["unchanged-frame", "--logs", "logs"]);

    assert!(!outcome.succeeded);
}
