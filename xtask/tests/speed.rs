use std::fmt::Write as _;

use crate::fixture::Fixture;

const BUDGETS: &str = "# Architecture

## Speed budgets

| What | Budget |
|---|---|
| The work for one keystroke: edit, layout and display list | 95 in 100 within 4 ms (provisional) |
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
         frame 1 presented: since_start_ms=0.000 unix_ms={:.3} app_ms={app:.3} image_ms=4.000 present_ms=2.000\n",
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
}

#[test]
fn the_cold_open_report_gives_the_median_of_each_step_and_each_total_against_its_budget() {
    let outcome = cold_open_logs("speed_cold_open", 40.0).speed(&["cold-open", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Cold open: the median of each step, in milliseconds\n\
         \n\
         | Step | First launch | Later launch | After a reboot |\n\
         |---|---|---|---|\n\
         | Start to main | 5.0 | 5.0 | 5.0 |\n\
         | Opening the library file and making the app | 2.0 | 2.0 | 2.0 |\n\
         | Event loop | 13.0 | 13.0 | 13.0 |\n\
         | Window | 1.0 | 1.0 | 1.0 |\n\
         | Until the first frame starts | 4.0 | 7.0 | 55.0 |\n\
         | First frame: the app, with the launch read | 21.0 | 6.0 | 8.0 |\n\
         | First frame: drawing the image | 4.0 | 4.0 | 4.0 |\n\
         | First frame: presenting | 2.0 | 2.0 | 2.0 |\n\
         | **Total** (fastest to slowest) | **52.0** (50.0 to 54.0) | **40.0** (40.0 to 40.0) | **90.0** (90.0 to 90.0) |\n\
         | Launches | 3 | 1 | 1 |\n\
         \n\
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

fn frame(number: u32, unix_ms: f64, app_ms: f64, image_ms: f64) -> String {
    format!(
        "frame {number} presented: since_start_ms=0.000 unix_ms={unix_ms:.3} app_ms={app_ms:.3} \
         image_ms={image_ms:.3} present_ms=2.000\n"
    )
}

fn scrolling_log(slow_image_ms: f64, reached_start: u8) -> String {
    let mut log = "launch started: unix_ms=1000.000\n".to_owned() + &frame(1, 1050.0, 20.0, 4.0);
    log.push_str("wheel started: unix_ms=2000.000\n");
    for number in 2..=200 {
        let (app_ms, image_ms) = if number % 50 == 0 {
            (6.0, slow_image_ms - 5.0)
        } else {
            (1.0, 7.0)
        };
        log.push_str(&frame(
            number,
            20.0f64.mul_add(f64::from(number), 2000.0),
            app_ms,
            image_ms,
        ));
    }
    log + &format!("wheel stopped: unix_ms=7000.000 clicks=600 reached_start={reached_start}\n")
}

#[test]
fn the_scrolling_report_counts_the_frames_over_the_budget_s_time_after_the_wheel_starts() {
    let outcome = Fixture::new("speed_scrolling")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/scrolling/scrolling.log", &scrolling_log(15.0, 1))
        .speed(&["scrolling", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        "Scrolling: 600 clicks of the wheel, 4 ms apart, from the end of the notebook to its start\n\
         \n\
         | Milliseconds | Median | 99 in 100 within | Slowest |\n\
         |---|---|---|---|\n\
         | Frame | 10.0 | 18.0 | 18.0 |\n\
         | The app, with any wait for storage | 1.0 | 6.0 | 6.0 |\n\
         | Drawing the image | 7.0 | 10.0 | 10.0 |\n\
         | Presenting | 2.0 | 2.0 | 2.0 |\n\
         \n\
         Frames: 199, of which 4 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 4 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 2.01 frames in 100 over 16.7 ms, over the budget of 1 in 100\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn scrolling_within_the_budget_passes() {
    let outcome = Fixture::new("speed_scrolling_within")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/scrolling/scrolling.log", &scrolling_log(13.0, 1))
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 0 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 0 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 0.00 frames in 100 over 16.7 ms, within 1 in 100\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn scrolling_over_its_budget_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_scrolling_over")
        .file("docs/architecture.md", BUDGETS)
        .file("logs/scrolling/scrolling.log", &scrolling_log(16.8, 1))
        .speed(&["scrolling", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "Frames: 199, of which 4 took over 16.7 ms\n\
         Frames in which the app's part took over 1 ms: 4, with a median of 6.0 ms, and 4 of them took over 16.7 ms\n\
         \n\
         Scrolling fast through 200 notes: 2.01 frames in 100 over 16.7 ms, over the budget of 1 in 100\n"
    ));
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
    let outcome = Fixture::new("speed_unknown").speed(&["typing"]);

    assert_eq!(
        outcome.output,
        "there is no measurement named typing\n\
         \n\
         usage: cargo xtask speed [measurement...] [--logs <folder>]\n\
         \n\
         Without --logs, it builds the programs, measures and keeps the logs under \
         /var/tmp/notebook-rust/speed/<measurement>.\n\
         With --logs, it reports the logs already in <folder>/<measurement>.\n\
         \n\
         measurements:\n  \
         cold-open  launches the program on the large generated library, from process start to the first frame\n  \
         scrolling  turns the wheel fast from the end of the large generated library to its start\n  \
         reading    reads the large generated library on the storage thread, one screen of blocks at a time\n"
    );
    assert!(!outcome.succeeded);
}
