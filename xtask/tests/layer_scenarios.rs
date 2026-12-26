use std::fmt::Write as _;
use std::path::Path;

use crate::fixture::{CheckOutcome, Fixture};

const SCREEN_BYTES: u64 = 4_320_000;

struct RunResult {
    drawing_95_in_100: f64,
    slowest_drawing: f64,
    bytes_kept: Option<u64>,
    bytes_kept_before_the_measured_frames: Option<u64>,
}

const fn run(drawing_95_in_100: f64, bytes_kept: Option<u64>) -> RunResult {
    RunResult {
        drawing_95_in_100,
        slowest_drawing: drawing_95_in_100,
        bytes_kept,
        bytes_kept_before_the_measured_frames: None,
    }
}

fn log_of(switches: &str, result: &RunResult) -> String {
    let mut log = format!("scenario run: switches=\"{switches}\"\n");
    let mut frame = |number: u32, unix_ms: f64, draw_ms: f64, bytes_kept: Option<u64>| {
        writeln!(
            log,
            "frame {number} presented: since_start_ms={0:.3} unix_ms={unix_ms:.3} app_ms=1.000 draw_ms={draw_ms:.3} \
             software_driver=false",
            unix_ms - 1000.0
        )
        .unwrap();
        if let Some(bytes) = bytes_kept {
            writeln!(
                log,
                "frame {number} kept images: drawn_again=0 drawn_ahead=0 only_composed=3 bytes_kept={bytes}"
            )
            .unwrap();
        }
    };
    frame(
        1,
        1000.0,
        90.0,
        result.bytes_kept_before_the_measured_frames,
    );
    for number in 0..100 {
        let draw_ms = match number {
            0..94 => 0.5,
            94..99 => result.drawing_95_in_100,
            _ => result.slowest_drawing,
        };
        frame(
            number + 2,
            f64::from(number).mul_add(100.0, 2100.0),
            draw_ms,
            result
                .bytes_kept
                .map(|bytes| if number == 50 { bytes } else { 1000 }),
        );
    }
    frame(102, 13_000.0, 90.0, Some(99_000_000));
    let started = "scenario started: since_start_ms=1000.000 unix_ms=2000.000\n";
    let stopped = "scenario stopped: since_start_ms=11500.000 unix_ms=12500.000\n";
    log + started + stopped
}

fn with_runs(
    fixture: Fixture,
    scenario: &str,
    off_switches: &str,
    on: &[RunResult; 3],
    off: &[RunResult; 3],
) -> Fixture {
    let mut fixture = fixture;
    for (way, switches, runs) in [("on", "", on), ("off", off_switches, off)] {
        for (number, result) in (1..).zip(runs) {
            fixture = fixture.file(
                &format!("logs/{scenario}/{way}-{number}.log"),
                &log_of(switches, result),
            );
        }
    }
    fixture
}

fn alike(drawing_95_in_100: f64) -> [RunResult; 3] {
    [0.0, 0.1, 0.2].map(|more| run(drawing_95_in_100 + more, Some(SCREEN_BYTES)))
}

fn every_scenario(name: &str) -> Fixture {
    let strip_pan_on = [
        run(4.0, Some(3 * SCREEN_BYTES)),
        run(4.4, Some(4 * SCREEN_BYTES)),
        RunResult {
            bytes_kept_before_the_measured_frames: Some(5 * SCREEN_BYTES),
            ..run(4.1, Some(3 * SCREEN_BYTES))
        },
    ];
    let strip_pan_off = [
        run(9.0, Some(SCREEN_BYTES)),
        RunResult {
            slowest_drawing: 40.0,
            ..run(8.0, Some(SCREEN_BYTES))
        },
        run(8.5, Some(SCREEN_BYTES)),
    ];
    let mut fixture = with_runs(
        Fixture::new(name),
        "strip-pan",
        "--layers-off panes",
        &strip_pan_on,
        &strip_pan_off,
    );
    for (scenario, off_switches, on, off) in [
        ("notebook-scroll", "--layers-off notebook-view", 3.0, 5.0),
        (
            "note-list-scroll",
            "--layers-off scrolled-content",
            3.0,
            3.1,
        ),
        ("sidebars", "--layers-off panes,animations", 6.0, 5.0),
        ("toolbar-fade", "--layers-off animations", 2.0, 2.3),
        ("spinner", "--layers-off root", 2.0, 2.0),
    ] {
        fixture = with_runs(fixture, scenario, off_switches, &alike(on), &alike(off));
    }
    with_runs(
        fixture,
        "typing",
        "--straight-through --band-length 128",
        &alike(3.0),
        &[1.0, 1.1, 1.2].map(|drawing| run(drawing, None)),
    )
}

fn assert_refused(outcome: &CheckOutcome, why: &str) {
    assert!(!outcome.succeeded);
    assert!(outcome.output.starts_with(why), "{}", outcome.output);
}

const TABLE_HEAD: &str = "\
| Scenario | Switches of the runs with layers off | Drawing with layers on, 95 in 100, ms | With them off | Spread | With layers on it is | Whole refreshes long frames took, on and off | Most kept, on and off, MB |
|---|---|---|---|---|---|---|---|
";

#[test]
fn the_table_holds_each_scenario_s_middle_run_of_each_way_and_their_spread() {
    let fixture = every_scenario("layer_scenarios_table");

    let outcome = fixture.layer_scenarios(&["--logs", "logs"]);

    let rows = "\
| The strip's pan | `--layers-off panes` | 4.10 (4.00, 4.40, 4.10) | 8.50 (9.00, 8.00, 8.50) | 1.00 | faster by 4.40 | 0, 0, 0 and 0, 2, 0 | 21.6 and 4.3 |
| The notebook view's scroll | `--layers-off notebook-view` | 3.10 (3.00, 3.10, 3.20) | 5.10 (5.00, 5.10, 5.20) | 0.20 | faster by 2.00 | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |
| The note list's scroll | `--layers-off scrolled-content` | 3.10 (3.00, 3.10, 3.20) | 3.20 (3.10, 3.20, 3.30) | 0.20 | within the spread | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |
| A sidebar sliding | `--layers-off panes,animations` | 6.10 (6.00, 6.10, 6.20) | 5.10 (5.00, 5.10, 5.20) | 0.20 | slower by 1.00 | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |
| The toolbar's fade | `--layers-off animations` | 2.10 (2.00, 2.10, 2.20) | 2.40 (2.30, 2.40, 2.50) | 0.20 | faster by 0.30 | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |
| A spinner over a still screen | `--layers-off root` | 2.10 (2.00, 2.10, 2.20) | 2.10 (2.00, 2.10, 2.20) | 0.20 | within the spread | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |
| Typing in a note | `--straight-through --band-length 128` | 3.10 (3.00, 3.10, 3.20) | 1.10 (1.00, 1.10, 1.20) | 0.20 | slower by 2.00 | 0, 0, 0 and 0, 0, 0 | 4.3 and none |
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
    let outcome = every_scenario("layer_scenarios_named").layer_scenarios(&[
        "note-list-scroll",
        "--logs",
        "logs",
    ]);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| The note list's scroll | `--layers-off scrolled-content` | 3.10 (3.00, 3.10, 3.20) | 3.20 \
             (3.10, 3.20, 3.30) | 0.20 | within the spread | 0, 0, 0 and 0, 0, 0 | 4.3 and 4.3 |\n\nTable: \
             logs/table.md\n"
        )
    );
}

#[test]
fn the_table_of_the_mac_app_s_runs_holds_the_scenarios_it_has() {
    let outcome = every_scenario("layer_scenarios_mac_app").layer_scenarios(&[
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

#[test]
fn a_frame_started_in_the_scenario_and_presented_after_its_stop_counts() {
    let last_frame_in_time = "unix_ms=12000.000";
    let log = log_of(
        "",
        &RunResult {
            slowest_drawing: 40.0,
            ..run(3.0, Some(SCREEN_BYTES))
        },
    );
    assert!(log.contains(last_frame_in_time));

    let outcome = every_scenario("layer_scenarios_straddling_frame")
        .file(
            "logs/typing/on-1.log",
            &log.replace(last_frame_in_time, "unix_ms=12500.500"),
        )
        .layer_scenarios(&["typing", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| Typing in a note | `--straight-through --band-length 128` | 3.10 (3.00, 3.10, 3.20) | 1.10 \
             (1.00, 1.10, 1.20) | 0.20 | slower by 2.00 | 2, 0, 0 and 0, 0, 0 | 4.3 and none |\n\nTable: \
             logs/table.md\n"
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
    let log = with_a_finished_line_after_each_frame(&log_of("", &run(3.0, None)), 7.0);

    let outcome = every_scenario("layer_scenarios_finished_frames")
        .file("logs/typing/on-1.log", &log)
        .layer_scenarios(&["typing", "--logs", "logs"]);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| Typing in a note | `--straight-through --band-length 128` | 3.20 (7.00, 3.10, 3.20) | 1.10 \
             (1.00, 1.10, 1.20) | 3.90 | within the spread | 0, 0, 0 and 0, 0, 0 | 4.3 and none |\n\nTable: \
             logs/table.md\n"
        )
    );
}

#[test]
fn a_run_with_a_frame_the_graphics_card_never_reported_is_refused() {
    let log = with_a_finished_line_after_each_frame(&log_of("", &run(3.0, None)), 7.0)
        + "frames lost: since_start_ms=1.000 unix_ms=1001.000 count=1\n";

    let outcome = every_scenario("layer_scenarios_lost_frames")
        .file("logs/typing/on-2.log", &log)
        .layer_scenarios(&["typing", "--logs", "logs"]);

    assert_refused(
        &outcome,
        "cannot measure: logs/typing/on-2.log has frames the graphics card never reported finishing\n",
    );
}

#[test]
fn a_run_drawn_on_the_software_driver_is_refused() {
    let log = log_of("", &run(3.0, None)).replace("software_driver=false", "software_driver=true");

    let outcome = every_scenario("layer_scenarios_software_driver")
        .file("logs/typing/on-2.log", &log)
        .layer_scenarios(&["typing", "--logs", "logs"]);

    assert_refused(
        &outcome,
        "cannot measure: logs/typing/on-2.log has frames the software driver drew in place of the graphics card\n",
    );
}

#[test]
fn a_run_whose_input_did_not_reach_the_window_is_refused() {
    let log = log_of("", &run(3.0, None));
    let few_frames: String = log
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("frame 5"))
        .collect();

    let outcome = every_scenario("layer_scenarios_few_frames")
        .file("logs/typing/off-3.log", &few_frames)
        .layer_scenarios(&["typing", "--logs", "logs"]);

    assert_refused(
        &outcome,
        "cannot measure: logs/typing/off-3.log has 89 frames in its scenario, fewer than 100: the input did not reach \
         the window\n",
    );
}

#[test]
fn an_unknown_scenario_or_option_and_a_switch_for_logs_already_taken_are_refused_with_the_usage() {
    let fixture = every_scenario("layer_scenarios_refusals");

    for (arguments, why) in [
        (
            &["scrolling"][..],
            "there is no scenario named scrolling\n\nusage: cargo xtask layer-scenarios ",
        ),
        (
            &["--layer-off", "root"],
            "there is no option --layer-off\n\nusage: ",
        ),
        (&["--layers-off"], "--layers-off names no value\n\nusage: "),
        (
            &[
                "typing",
                "--layers-off",
                "notebook-view",
                "--layers-off",
                "root",
            ],
            "--layers-off is given twice; name every kind in one list\n\nusage: ",
        ),
        (
            &["--straight-through", "--straight-through"],
            "--straight-through is given twice\n\nusage: ",
        ),
        (
            &["--band-length", "128", "--band-length", "512"],
            "--band-length is given twice\n\nusage: ",
        ),
        (
            &["--layers-off", "root,sidebar"],
            "there is no kind of layer named sidebar; the kinds are root, scrolled-content, notebook-view, panes, \
             animations, overlays\n\nusage: ",
        ),
        (
            &["--band-length", "long"],
            "--band-length takes a whole number of points from 1\n\nusage: ",
        ),
        (
            &["strip-pan", "--in-the-mac-app"],
            "strip-pan does not run in the Mac app\n\nusage: ",
        ),
        (
            &["--logs", "logs", "--band-length", "128"],
            "--logs reports runs already taken, so it takes no switch\n\nusage: ",
        ),
    ] {
        assert_refused(&fixture.layer_scenarios(arguments), why);
    }
}

#[test]
fn the_task_takes_the_kinds_of_layer_the_program_takes() {
    let program_source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/notebook-app/src/frame_layer_switches.rs");
    let program_source = std::fs::read_to_string(program_source).unwrap();
    let kinds: Vec<String> = program_source
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("(\"")?
                .split_once("\", LayerKind::")
        })
        .map(|(name, _)| name.replace(' ', "-"))
        .collect();
    assert_eq!(
        kinds,
        [
            "root",
            "scrolled-content",
            "notebook-view",
            "panes",
            "animations",
            "overlays"
        ]
    );

    let outcome =
        every_scenario("layer_scenarios_kinds").layer_scenarios(&["--layers-off", "none"]);

    assert_refused(
        &outcome,
        &format!(
            "there is no kind of layer named none; the kinds are {}\n",
            kinds.join(", ")
        ),
    );
}
