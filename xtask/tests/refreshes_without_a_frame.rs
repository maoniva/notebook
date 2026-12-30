use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::scratch::test_folder;

const REFRESH_MS: f64 = 1000.0 / 60.0;
const MOVES: u32 = 240;
const LATE: [u32; 4] = [60, 100, 140, 180];

#[derive(Clone, Copy)]
enum Played {
    Punctual,
    FramesSeventeenMillisecondsLate,
    TouchesTenMillisecondsLate,
    NoTouchRecorded,
}

fn record_drag(folder: &Path, played: Played, line_height: &str) {
    let (mut timing, mut fingers) = (String::new(), String::new());
    for number in 0..MOVES {
        let refresh = f64::from(number).mul_add(REFRESH_MS, 10_000.0);
        let late = LATE.contains(&number);
        let (made, told, drawn) = match played {
            Played::FramesSeventeenMillisecondsLate if late => (-10.0, -5.0, None),
            Played::TouchesTenMillisecondsLate if late => (0.0, REFRESH_MS - 5.0, None),
            _ => (-10.0, -5.0, Some(0.0)),
        };
        let seconds = |after: f64| (refresh + after) / 1000.0;
        writeln!(timing, "told-move {:.4}", seconds(told)).expect("text");
        if let Some(drawn) = drawn {
            writeln!(timing, "drawn {:.4}", seconds(drawn)).expect("text");
        }
        if !matches!(played, Played::NoTouchRecorded) {
            writeln!(
                fingers,
                "move {:.4} {:.4} 200.00 845.00",
                seconds(made),
                seconds(told)
            )
            .expect("text");
        }
    }
    fs::create_dir_all(folder).expect("a folder");
    fs::write(folder.join("app-scrolled-touch-timing.txt"), timing).expect("the timing");
    fs::write(
        folder.join("app-scrolled-touch-timing-fingers.txt"),
        fingers,
    )
    .expect("the fingers");
    fs::write(folder.join("line-height.txt"), line_height).expect("the line height");
}

fn count(name: &str, first: Played, stopped: Played, first_line_height: &str) -> Vec<String> {
    let folder = test_folder(name);
    let _gone = fs::remove_dir_all(&folder);
    record_drag(&folder.join("first"), first, first_line_height);
    record_drag(&folder.join("second"), Played::Punctual, "17000\n");
    record_drag(&folder.join("third"), Played::Punctual, "17000\n");
    record_drag(&folder.join("stopped"), stopped, "17000\n");
    let mut stops = String::new();
    for number in 0..7 {
        let start = 10.0 + f64::from(LATE[number % 4]) * REFRESH_MS / 1000.0 - 0.012;
        writeln!(stops, "{start:.4} {:.4}", start + 0.02).expect("text");
    }
    fs::write(folder.join("stops.txt"), stops).expect("the stops");
    let tool = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tools/ios-scenarios/refreshes_without_a_frame.py");
    let output = Command::new("python3")
        .arg("-I")
        .arg(tool)
        .arg(&folder)
        .output()
        .expect("python3 runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::remove_dir_all(&folder).expect("the folder goes");
    String::from_utf8(output.stdout)
        .expect("text")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_single_frame_the_app_drops_is_a_refresh_with_a_touch_in_time() {
    let said = count(
        "a-frame-dropped",
        Played::FramesSeventeenMillisecondsLate,
        Played::FramesSeventeenMillisecondsLate,
        "17000\n",
    );
    assert!(
        said[0].starts_with(
            "first: 4 of 228 refreshes without a frame, 4 of them with a touch in time;"
        ),
        "{said:?}"
    );
    assert_eq!(said.last().map(String::as_str), Some("ALL AS EXPECTED"));
}

#[test]
fn a_frame_missing_because_the_finger_was_late_has_no_touch_in_time() {
    let said = count(
        "a-finger-late",
        Played::TouchesTenMillisecondsLate,
        Played::FramesSeventeenMillisecondsLate,
        "17000\n",
    );
    assert!(
        said[0].starts_with(
            "first: 4 of 228 refreshes without a frame, 0 of them with a touch in time;"
        ),
        "{said:?}"
    );
}

#[test]
fn stops_of_the_app_that_leave_no_gap_fail_the_count() {
    let said = count(
        "stops-unseen",
        Played::Punctual,
        Played::Punctual,
        "17000\n",
    );
    assert!(
        said.iter()
            .any(|line| line.starts_with("FAIL: 0 of 7 stops"))
    );
    assert_eq!(said.last().map(String::as_str), Some("NOT AS EXPECTED"));
}

#[test]
fn a_drag_with_no_touch_recorded_or_the_wrong_line_height_is_no_drag() {
    for (name, played, line_height) in [
        ("no-touch-recorded", Played::NoTouchRecorded, "17000\n"),
        ("another-line-height", Played::Punctual, "15294\n"),
        ("no-line-height", Played::Punctual, ""),
    ] {
        let said = count(
            name,
            played,
            Played::FramesSeventeenMillisecondsLate,
            line_height,
        );
        assert!(
            said[0].starts_with("FAIL: first was no drag of the line height"),
            "{said:?}"
        );
        assert_eq!(said.last().map(String::as_str), Some("NOT AS EXPECTED"));
    }
}
