use std::fmt::Write as _;

use crate::fixture::{CheckOutcome, Fixture};
use crate::scenario_log::{ScenarioRun, scenario_log, scenario_run, with_too_few_frames};

fn with_runs(fixture: Fixture, scenario: &str, runs: &[ScenarioRun; 3]) -> Fixture {
    let mut fixture = fixture;
    for (number, run) in (1..).zip(runs) {
        fixture = fixture.file(&format!("logs/{scenario}/{number}.log"), &scenario_log(run));
    }
    fixture
}

fn every_scenario(name: &str) -> Fixture {
    let strip_pan = [
        scenario_run(9.0),
        ScenarioRun {
            slowest_drawing: 40.0,
            ..scenario_run(8.0)
        },
        scenario_run(8.5),
    ];
    let mut fixture = with_runs(Fixture::new(name), "strip-pan", &strip_pan);
    for (scenario, drawing_95_in_100) in [
        ("notebook-scroll", 5.0),
        ("note-list-scroll", 3.0),
        ("sidebars", 6.0),
        ("toolbar-fade", 2.0),
        ("typing", 1.0),
    ] {
        let runs = [0.0, 0.1, 0.2].map(|more| scenario_run(drawing_95_in_100 + more));
        fixture = with_runs(fixture, scenario, &runs);
    }
    fixture
}

fn assert_refused(outcome: &CheckOutcome, why: &str) {
    assert!(!outcome.succeeded);
    assert!(outcome.output.starts_with(why), "{}", outcome.output);
}

const TABLE_HEAD: &str = "\
| Scenario | Drawing, 95 in 100, ms | Spread | Whole refreshes long frames took |
|---|---|---|---|
";

#[test]
fn the_table_holds_each_scenario_s_middle_run_and_the_spread_of_its_three() {
    let fixture = every_scenario("drawing_scenarios_table");

    let outcome = fixture.drawing_scenarios(&["--logs", "logs"]);

    let rows = "\
| The strip's pan | 8.50 (9.00, 8.00, 8.50) | 1.00 | 0, 2, 0 |
| The notebook view's scroll | 5.10 (5.00, 5.10, 5.20) | 0.20 | 0, 0, 0 |
| The note list's scroll | 3.10 (3.00, 3.10, 3.20) | 0.20 | 0, 0, 0 |
| A sidebar sliding | 6.10 (6.00, 6.10, 6.20) | 0.20 | 0, 0, 0 |
| The toolbar's fade | 2.10 (2.00, 2.10, 2.20) | 0.20 | 0, 0, 0 |
| Typing in a note | 1.10 (1.00, 1.10, 1.20) | 0.20 | 0, 0, 0 |
";
    assert_eq!(
        outcome.output,
        format!("{TABLE_HEAD}{rows}\nTable: logs/table.md\n")
    );
    assert!(outcome.succeeded);
    assert_eq!(fixture.read("logs/table.md"), format!("{TABLE_HEAD}{rows}"));
}

#[test]
fn a_scenario_named_has_the_table_s_one_row() {
    let outcome = every_scenario("drawing_scenarios_named").drawing_scenarios(&[
        "note-list-scroll",
        "--logs",
        "logs",
    ]);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| The note list's scroll | 3.10 (3.00, 3.10, 3.20) | 0.20 | 0, 0, 0 |\n\nTable: \
             logs/table.md\n"
        )
    );
}

#[test]
fn the_table_of_the_mac_app_s_runs_holds_the_scenarios_it_has() {
    let outcome = every_scenario("drawing_scenarios_mac_app").drawing_scenarios(&[
        "--in-the-mac-app",
        "--logs",
        "logs",
    ]);

    let shown: Vec<&str> = outcome
        .output
        .lines()
        .skip(2)
        .filter_map(|row| row.strip_prefix("| ")?.split(" |").next())
        .collect();
    assert_eq!(
        shown,
        [
            "The notebook view's scroll",
            "The note list's scroll",
            "A sidebar sliding",
            "The toolbar's fade",
            "Typing in a note",
        ]
    );
    assert!(outcome.succeeded);
}

fn typing_with_run(name: &str, number: u8, log: &str) -> CheckOutcome {
    every_scenario(name)
        .file(&format!("logs/typing/{number}.log"), log)
        .drawing_scenarios(&["typing", "--logs", "logs"])
}

#[test]
fn a_frame_started_in_the_scenario_and_presented_after_its_stop_counts() {
    let last_frame_in_time = "unix_ms=12000.000";
    let log = scenario_log(&ScenarioRun {
        slowest_drawing: 40.0,
        ..scenario_run(1.0)
    });
    assert!(log.contains(last_frame_in_time));

    let outcome = typing_with_run(
        "drawing_scenarios_straddling_frame",
        1,
        &log.replace(last_frame_in_time, "unix_ms=12500.500"),
    );

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| Typing in a note | 1.10 (1.00, 1.10, 1.20) | 0.20 | 2, 0, 0 |\n\nTable: logs/table.md\n"
        )
    );
}

fn with_a_finished_line_after_each_frame(log: &str, drawing_ms: f64) -> String {
    let mut finished = String::new();
    for line in log.lines() {
        writeln!(finished, "{line}").unwrap();
        if line.contains(" presented: ") {
            writeln!(
                finished,
                "frame finished: since_start_ms=1.000 unix_ms=1001.000 drawing_ms={drawing_ms:.3}"
            )
            .unwrap();
        }
    }
    finished
}

#[test]
fn a_frame_the_graphics_card_finished_later_counts_to_when_it_finished() {
    let log = with_a_finished_line_after_each_frame(&scenario_log(&scenario_run(1.0)), 7.0);

    let outcome = typing_with_run("drawing_scenarios_finished_frames", 1, &log);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| Typing in a note | 1.20 (7.00, 1.10, 1.20) | 5.90 | 0, 0, 0 |\n\nTable: logs/table.md\n"
        )
    );
}

#[test]
fn a_run_with_a_frame_the_graphics_card_never_reported_is_refused() {
    let log = with_a_finished_line_after_each_frame(&scenario_log(&scenario_run(1.0)), 7.0)
        + "frames lost: since_start_ms=1.000 unix_ms=1001.000 count=1\n";

    assert_refused(
        &typing_with_run("drawing_scenarios_lost_frames", 2, &log),
        "cannot measure: logs/typing/2.log has frames the graphics card never reported finishing\n",
    );
}

#[test]
fn a_run_whose_window_was_not_given_an_input_is_refused() {
    let log =
        scenario_log(&scenario_run(1.0)) + "input not given: no view is where the click goes\n";

    assert_refused(
        &typing_with_run("drawing_scenarios_input_not_given", 2, &log),
        "cannot measure: logs/typing/2.log has an input the window was not given\n",
    );
}

#[test]
fn a_run_drawn_on_the_software_driver_is_refused() {
    let log =
        scenario_log(&scenario_run(1.0)).replace("software_driver=false", "software_driver=true");

    assert_refused(
        &typing_with_run("drawing_scenarios_software_driver", 2, &log),
        "cannot measure: logs/typing/2.log has frames the software driver drew in place of the graphics card\n",
    );
}

#[test]
fn a_run_with_too_few_frames_is_refused() {
    let log = with_too_few_frames(&scenario_log(&scenario_run(1.0)));

    assert_refused(
        &typing_with_run("drawing_scenarios_few_frames", 3, &log),
        "cannot measure: logs/typing/3.log has 89 frames in its scenario, fewer than 100\n",
    );
}

#[test]
fn an_unknown_scenario_or_option_is_refused_with_the_usage() {
    let fixture = every_scenario("drawing_scenarios_refusals");

    for (arguments, why) in [
        (
            &["scrolling"][..],
            "there is no scenario named scrolling\n\nusage: cargo xtask drawing-scenarios ",
        ),
        (&["--log", "logs"], "there is no option --log\n\nusage: "),
        (&["--logs"], "--logs names no folder\n\nusage: "),
        (
            &["strip-pan", "--in-the-mac-app"],
            "strip-pan does not run in the Mac app\n\nusage: ",
        ),
    ] {
        assert_refused(&fixture.drawing_scenarios(arguments), why);
    }
}
