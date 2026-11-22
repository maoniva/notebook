use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use geometry::{Point, Size, Vector};
use host_contract::{
    Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, ScrollDelta,
    ScrollEvent, ScrollPhase,
};
use host_test::{TestHost, linux_desktop_state};
use notebook_app::{NotebookApp, wall_clock};
use notebook_store_sqlite::start_storage_thread;

const WINDOW: Size = Size::new(1200.0, 900.0);
const IN_THE_NOTE_LIST: Point = Point::new(125.0, 478.0);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const LINES_BETWEEN_PRESSES: f32 = 4.0;
const MOST_WHEEL_LINES: u32 = 10_000;
const RANDOM_SEED: u64 = 127;

/// Times the note list of the library file at `library_file` in a 1200 by 900 window of the test host, with the
/// notes sidebar open, as `measure-note-list` does.
///
/// It turns the wheel over the note list one line at a time from its end to its start, writing `note list frame:
/// ms=..` for each line: the wheel's event and the frame after it, the app's part. Then it goes down the list again,
/// a few rows at a time, pressing the row in the middle of the list each time, writing `go to note: ms=..` for each
/// press: the press, its release and the frame after them, with every read the app waits for.
///
/// # Errors
///
/// Returns why when storage fails, the library holds no note, or the note list never shows.
pub fn time_note_list(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), RANDOM_SEED);
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    settle(&mut host);
    if host.app().note_list_offset().is_none() || host.app().notes().is_empty() {
        return Err("the note list does not show".to_owned());
    }
    for _ in 0..MOST_WHEEL_LINES {
        if host.app().note_list_offset() == Some(0.0) {
            break;
        }
        let started = Instant::now();
        turn_wheel(&mut host, -1.0);
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        write_line(out, "note list frame", started)?;
    }
    settle(&mut host);
    let rows = host.app().notes().len();
    for _ in 0..rows.div_ceil(4) {
        let started = Instant::now();
        press_and_release(&mut host);
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        write_line(out, "go to note", started)?;
        settle(&mut host);
        turn_wheel(&mut host, LINES_BETWEEN_PRESSES);
        settle(&mut host);
    }
    Ok(())
}

fn write_line(out: &mut dyn Write, what: &str, started: Instant) -> Result<(), String> {
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    writeln!(out, "{what}: ms={milliseconds:.3}").map_err(|error| error.to_string())
}

fn turn_wheel(host: &mut TestHost<NotebookApp>, lines: f32) {
    host.send_scroll(ScrollEvent {
        delta: ScrollDelta::Lines(Vector::new(0.0, lines)),
        phase: ScrollPhase::Wheel,
        position: IN_THE_NOTE_LIST,
        modifiers: Modifiers::NONE,
    });
}

fn press_and_release(host: &mut TestHost<NotebookApp>) {
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        host.send_pointer(PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position: IN_THE_NOTE_LIST,
            button: Some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
        });
    }
}

fn settle(host: &mut TestHost<NotebookApp>) {
    for _ in 0..MOST_FRAMES_TO_SETTLE {
        std::thread::sleep(Duration::from_millis(1));
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        if host.refresh().is_none() && host.app().note_list_offset().is_some() {
            return;
        }
    }
}
