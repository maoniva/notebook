use std::fmt::Write as _;

use crate::fixture::Fixture;
use crate::speed::{frame, launch_log};

const FIRST_USE_STEPS: [&str; 4] = [
    "turning the wheel",
    "typing",
    "opening and closing the notes sidebar",
    "opening and closing the info sidebar",
];

fn first_use_log(start: f64, cold_open: f64, slowest_ms: f64, framed_steps: usize) -> String {
    let mut log = launch_log(start, cold_open, 10.0);
    let mut at = start + 1000.0;
    for (index, step) in FIRST_USE_STEPS.iter().enumerate() {
        writeln!(
            log,
            "first use step started: unix_ms={at:.3} step=\"{step}\""
        )
        .unwrap();
        if index < framed_steps {
            let whole = if index == 1 { slowest_ms } else { 8.0 };
            log.push_str(&frame(
                2 + u32::try_from(index).unwrap(),
                at + 50.0,
                2.0,
                whole - 2.0,
            ));
        }
        at += 1000.0;
    }
    writeln!(log, "first use ended: unix_ms={at:.3}").unwrap();
    log
}

fn first_use_logs(name: &str, arrangement: &str, slowest_ms: f64, framed_steps: usize) -> Fixture {
    let mut fixture = Fixture::new(name);
    for (number, start) in [(1, 10_000.0), (2, 20_000.0)] {
        fixture = fixture
            .file(
                &format!("logs/first-use/{arrangement}-after-install-{number:02}.log"),
                &first_use_log(start, 200.0, slowest_ms + f64::from(number), framed_steps),
            )
            .file(
                &format!("logs/first-use/{arrangement}-later-launch-{number:02}.log"),
                &first_use_log(start + 5000.0, 140.0, 9.0, framed_steps),
            );
    }
    fixture
}

const FIRST_USE_HEADER: &str = "First use: the median of the launches in milliseconds, with the fastest and the \
                                slowest\n\
                                \n\
                                | Arrangement | Cold open after an install | Slowest frame after the first, after an \
                                install | Cold open, later launch | Slowest frame after the first, later launch |\n\
                                |---|---|---|---|---|\n";

#[test]
fn the_first_use_report_holds_the_cold_open_and_the_slowest_frame_after_the_first_after_an_install()
{
    let outcome =
        first_use_logs("speed_first_use", "kept", 20.0, 4).speed(&["first-use", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        format!(
            "{FIRST_USE_HEADER}\
             | kept | 200.0 (200.0 to 200.0) | 21.5 (21.0 to 22.0) | 140.0 (140.0 to 140.0) | 9.0 (9.0 to 9.0) |\n\
             \n\
             kept: the cold open after an install: 200.0 ms, within 240 ms\n\
             kept: the slowest frame after the first, after an install: 22.0 ms, within 33.3 ms\
             , though xtask/src/speed_budgets.rs records it as not held, #497 (docs/not-yet.md, \"No stutter on the notes sidebar's first opening after an install on Linux\"); \
             once it holds in three runs, take its record of not held out of xtask/src/speed_budgets.rs and say so on #497\n\
             kept: the slowest frame after the first, later launch: 9.0 ms, within 33.3 ms\n"
        )
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_frame_after_the_first_over_two_refreshes_is_reported_as_not_held_with_its_issue() {
    let outcome = first_use_logs("speed_first_use_over", "kept", 33.0, 4).speed(&[
        "first-use",
        "--logs",
        "logs",
    ]);

    assert!(outcome.output.ends_with(
        "kept: the slowest frame after the first, after an install: 35.0 ms, over the budget of 33.3 ms, not held, #497 (docs/not-yet.md, \"No stutter on the notes sidebar's first opening after an install on Linux\")\n\
         kept: the slowest frame after the first, later launch: 9.0 ms, within 33.3 ms\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn a_first_use_whose_step_drew_no_frame_is_not_reported() {
    let outcome = first_use_logs("speed_first_use_unframed", "kept", 20.0, 3).speed(&[
        "first-use",
        "--logs",
        "logs",
    ]);

    assert!(outcome.output.starts_with("cannot measure: "));
    assert!(outcome.output.ends_with(
        "kept-after-install-01.log: opening and closing the info sidebar drew no frame\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn the_first_use_arrangements_pass_when_one_of_them_holds_every_budget() {
    let mut fixture = Fixture::new("speed_first_use_arrangements");
    for (arrangement, slowest_ms) in [
        ("nothing", 80.0),
        ("warm-up", 40.0),
        ("kept-pipelines", 20.0),
        ("both", 18.0),
    ] {
        for (number, start) in [(1, 10_000.0), (2, 20_000.0)] {
            fixture = fixture
                .file(
                    &format!(
                        "logs/first-use-arrangements/{arrangement}-after-install-{number:02}.log"
                    ),
                    &first_use_log(start, 200.0, slowest_ms, 4),
                )
                .file(
                    &format!(
                        "logs/first-use-arrangements/{arrangement}-later-launch-{number:02}.log"
                    ),
                    &first_use_log(start + 5000.0, 140.0, 9.0, 4),
                );
        }
    }
    let outcome = fixture.speed(&["first-use-arrangements", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "| nothing | 200.0 (200.0 to 200.0) | 80.0 (80.0 to 80.0) | 140.0 (140.0 to 140.0) | 9.0 (9.0 to 9.0) |\n"
    ));
    assert!(outcome.output.contains(
        "nothing: the slowest frame after the first, after an install: 80.0 ms, over the budget of 33.3 ms, not held, #497 (docs/not-yet.md, \"No stutter on the notes sidebar's first opening after an install on Linux\")\n"
    ));
    assert!(outcome.output.ends_with(
        "both: the slowest frame after the first, after an install: 18.0 ms, within 33.3 ms\
         , though xtask/src/speed_budgets.rs records it as not held, #497 (docs/not-yet.md, \"No stutter on the notes sidebar's first opening after an install on Linux\"); \
         once it holds in three runs, take its record of not held out of xtask/src/speed_budgets.rs and say so on #497\n\
         both: the slowest frame after the first, later launch: 9.0 ms, within 33.3 ms\n\
         \n\
         The simplest arrangement that holds every budget: kept-pipelines\n"
    ));
    assert!(outcome.succeeded);
}

#[test]
fn the_first_use_arrangements_say_when_none_holds_every_budget() {
    let mut fixture = Fixture::new("speed_first_use_arrangements_over");
    for arrangement in ["nothing", "warm-up", "kept-pipelines", "both"] {
        fixture = fixture
            .file(
                &format!("logs/first-use-arrangements/{arrangement}-after-install-01.log"),
                &first_use_log(10_000.0, 200.0, 40.0, 4),
            )
            .file(
                &format!("logs/first-use-arrangements/{arrangement}-later-launch-01.log"),
                &first_use_log(15_000.0, 140.0, 9.0, 4),
            );
    }
    let outcome = fixture.speed(&["first-use-arrangements", "--logs", "logs"]);

    assert!(
        outcome
            .output
            .ends_with("\nNo arrangement holds every budget\n")
    );
}

#[test]
fn a_later_launch_with_a_frame_over_two_refreshes_is_reported_over_its_budget() {
    let mut fixture = Fixture::new("speed_first_use_later_launch_over");
    fixture = fixture
        .file(
            "logs/first-use/kept-after-install-01.log",
            &first_use_log(10_000.0, 200.0, 20.0, 4),
        )
        .file(
            "logs/first-use/kept-later-launch-01.log",
            &first_use_log(15_000.0, 140.0, 47.8, 4),
        );
    let outcome = fixture.speed(&["first-use", "--logs", "logs"]);

    assert!(outcome.output.ends_with(
        "kept: the slowest frame after the first, later launch: 47.8 ms, over the budget of 33.3 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn the_programs_compiled_after_the_warm_up_are_named() {
    let compiled = |name: &str| {
        format!("program compiled: since_start_ms=1.000 unix_ms=1.000 name=\"{name}\"\n")
    };
    let mut after_install = first_use_log(10_000.0, 200.0, 20.0, 4);
    after_install = after_install.replacen(
        "first use step started",
        &format!(
            "{}warm-up ended: since_start_ms=1.000 unix_ms=1.000 \n{}first use step started",
            compiled("BitmapText + Porter Duff"),
            compiled("BitmapText + Blend + Rect + Porter Duff")
        ),
        1,
    );
    let fixture = Fixture::new("speed_first_use_compiled_after_the_warm_up")
        .file("logs/first-use/kept-after-install-01.log", &after_install)
        .file(
            "logs/first-use/kept-later-launch-01.log",
            &first_use_log(15_000.0, 140.0, 9.0, 4),
        );
    let outcome = fixture.speed(&["first-use", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "\nkept: compiled after the warm-up, after an install: BitmapText + Blend + Rect + Porter Duff\n"
    ));
}
