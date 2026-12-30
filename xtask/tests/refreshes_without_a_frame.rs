use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::scratch::test_folder;

const REFRESH_MS: f64 = 1000.0 / 60.0;
const MOVES: u32 = 240;
const MOVES_WITHOUT_A_FRAME: [u32; 4] = [60, 100, 140, 180];
const DROPPED_WITH_ITS_TOUCH_IN_TIME: u32 = 60;
const DROPPED_WITH_ITS_TOUCH_TOO_LATE: u32 = 100;
const LAST_FRAME_BEFORE_THE_TOUCHES: u32 = 120;
const LAST_MOVE_WITH_A_TOUCH: u32 = 229;
const MOVE_AFTER_THE_TOUCHES_WITHOUT_A_FRAME: u32 = 234;
const LAST_MOVE: u32 = MOVES - 1;

#[derive(Clone, Copy)]
enum Played {
    Punctual,
    FramesDropped,
    FramesDroppedWhereTouchesAreShownSixMillisecondsLater,
    FrameOfTheLastMoveLate,
    TouchesLateAndTheirFramesMissing,
    TouchesEndingBeforeADroppedFrame,
    TouchesOnlyAfterTheLastFrame,
    NoTouchRecorded,
}

struct Move {
    made: Option<f64>,
    told: f64,
    drawn: Option<f64>,
}

fn move_of(played: Played, number: u32) -> Move {
    let has_no_frame = MOVES_WITHOUT_A_FRAME.contains(&number);
    let punctual = Move {
        made: Some(-10.0),
        told: -5.0,
        drawn: Some(0.0),
    };
    match played {
        Played::FramesDropped if has_no_frame => Move {
            drawn: None,
            ..punctual
        },
        Played::FramesDroppedWhereTouchesAreShownSixMillisecondsLater => Move {
            made: Some(match number {
                DROPPED_WITH_ITS_TOUCH_IN_TIME => -7.0,
                DROPPED_WITH_ITS_TOUCH_TOO_LATE => -4.0,
                _ => -6.0,
            }),
            told: -3.0,
            drawn: (number != DROPPED_WITH_ITS_TOUCH_IN_TIME
                && number != DROPPED_WITH_ITS_TOUCH_TOO_LATE)
                .then_some(0.0),
        },
        Played::FrameOfTheLastMoveLate if number == LAST_MOVE => Move {
            drawn: Some(300.0),
            ..punctual
        },
        Played::TouchesLateAndTheirFramesMissing if has_no_frame => Move {
            made: Some(0.0),
            told: REFRESH_MS - 5.0,
            drawn: None,
        },
        Played::TouchesEndingBeforeADroppedFrame => Move {
            made: (number <= LAST_MOVE_WITH_A_TOUCH).then_some(-10.0),
            drawn: (number != MOVE_AFTER_THE_TOUCHES_WITHOUT_A_FRAME).then_some(0.0),
            ..punctual
        },
        Played::TouchesOnlyAfterTheLastFrame => Move {
            made: (number > LAST_FRAME_BEFORE_THE_TOUCHES).then_some(-10.0),
            drawn: (number <= LAST_FRAME_BEFORE_THE_TOUCHES).then_some(0.0),
            ..punctual
        },
        Played::NoTouchRecorded => Move {
            made: None,
            ..punctual
        },
        _ => punctual,
    }
}

fn record_drag(folder: &Path, played: Played, line_height: &str) {
    let (mut timing, mut fingers) = (String::new(), String::new());
    for number in 0..MOVES {
        let refresh = f64::from(number).mul_add(REFRESH_MS, 10_000.0);
        let Move { made, told, drawn } = move_of(played, number);
        let seconds = |after: f64| (refresh + after) / 1000.0;
        writeln!(timing, "told-move {:.4}", seconds(told)).expect("text");
        if let Some(drawn) = drawn {
            writeln!(timing, "drawn {:.4}", seconds(drawn)).expect("text");
        }
        if let Some(made) = made {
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
    let folder = test_folder(&format!("refreshes-without-a-frame-{name}"));
    let _gone = fs::remove_dir_all(&folder);
    record_drag(&folder.join("first"), first, first_line_height);
    record_drag(&folder.join("second"), Played::Punctual, "17000\n");
    record_drag(&folder.join("third"), Played::Punctual, "17000\n");
    record_drag(&folder.join("stopped"), stopped, "17000\n");
    let mut stops = String::new();
    for number in 0..7 {
        let start =
            10.0 + f64::from(MOVES_WITHOUT_A_FRAME[number % 4]) * REFRESH_MS / 1000.0 - 0.012;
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
        Played::FramesDropped,
        Played::FramesDropped,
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
        Played::TouchesLateAndTheirFramesMissing,
        Played::FramesDropped,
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
            .any(|line| line.starts_with("FAIL: 0 of 7 stops")),
        "{said:?}"
    );
    assert_eq!(said.last().map(String::as_str), Some("NOT AS EXPECTED"));
}

#[test]
fn a_drag_with_no_touch_before_its_last_frame_or_the_wrong_line_height_is_no_drag() {
    for (name, played, line_height) in [
        ("no-touch-recorded", Played::NoTouchRecorded, "17000\n"),
        ("another-line-height", Played::Punctual, "15294\n"),
        ("no-line-height", Played::Punctual, ""),
        ("blank-line-height", Played::Punctual, "\n"),
        (
            "touches-after-the-last-frame",
            Played::TouchesOnlyAfterTheLastFrame,
            "17000\n",
        ),
    ] {
        let said = count(name, played, Played::FramesDropped, line_height);
        assert!(
            said[0].starts_with("FAIL: first was no drag of the line height"),
            "{said:?}"
        );
        assert_eq!(said.last().map(String::as_str), Some("NOT AS EXPECTED"));
    }
}

#[test]
fn a_touch_is_in_time_when_made_as_long_before_as_those_the_drag_s_frames_showed() {
    let said = count(
        "touch-shown-after-six-milliseconds",
        Played::FramesDroppedWhereTouchesAreShownSixMillisecondsLater,
        Played::FramesDropped,
        "17000\n",
    );
    assert!(
        said[0].starts_with(
            "first: 2 of 228 refreshes without a frame, 1 of them with a touch in time;"
        ),
        "{said:?}"
    );
}

#[test]
fn a_frame_that_comes_late_for_the_last_move_is_a_stall_with_a_touch_in_time() {
    let said = count(
        "last-move-late",
        Played::FrameOfTheLastMoveLate,
        Played::FramesDropped,
        "17000\n",
    );
    assert!(
        said[0].starts_with(
            "first: 18 of 246 refreshes without a frame, 18 of them with a touch in time;"
        ),
        "{said:?}"
    );
}

#[test]
fn a_gap_no_touch_follows_is_told_without_one() {
    let said = count(
        "no-touch-after",
        Played::TouchesEndingBeforeADroppedFrame,
        Played::FramesDropped,
        "17000\n",
    );
    assert!(
        said[1].starts_with("  gap of 33 ms at 3.69 s, no touch after it"),
        "{said:?}"
    );
}
