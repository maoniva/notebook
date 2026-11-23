use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use geometry::{Point, Rect, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_test::{TestHost, linux_desktop_state};
use interface_kit::{DescribesControls, Role};
use notebook_app::{NotebookApp, wall_clock};
use notebook_store_sqlite::start_storage_thread;

const WINDOW: Size = Size::new(1200.0, 900.0);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const MOST_WAITS_FOR_AN_ANSWER: u32 = 10_000;
const ROUNDS: u32 = 4;
const RANDOM_SEED: u64 = 136;

/// What is typed into the search field, one letter at a time: a rare word, the two most common, two words in
/// different blocks, and a word with accents typed without them.
pub const SEARCHES: [&str; 5] = ["rendezvous", "a", "the", "garden kept", "resume"];

/// Times searching the library file at `library_file` from the notes sidebar's search field, in a 1200 by 900 window
/// of the test host, as `measure-search` does.
///
/// It types each of [`SEARCHES`] into the search field a letter at a time, four times over, writing `search letter:
/// ms=..` for each letter: from the letter reaching the field to the frame that shows the answer to its search, with
/// the search on the storage thread, which the app does not wait for, and the frames drawn while it was out. After
/// each search it empties the field with its clear button.
///
/// # Errors
///
/// Returns why when storage fails, the search field never shows or a search is never answered.
pub fn time_search(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), RANDOM_SEED);
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    settle(&mut host);
    let field = control_rect(&host, Role::TextField, "Search")?;
    click(&mut host, field);
    settle(&mut host);
    for _ in 0..ROUNDS {
        for search in SEARCHES {
            for letter in search.chars() {
                let started = Instant::now();
                host.commit_text(&letter.to_string());
                wait_for_the_answer(&mut host)?;
                let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
                writeln!(out, "search letter: ms={milliseconds:.3}")
                    .map_err(|error| error.to_string())?;
            }
            let clear = control_rect(&host, Role::Button, "Clear")?;
            click(&mut host, clear);
            settle(&mut host);
        }
    }
    Ok(())
}

fn wait_for_the_answer(host: &mut TestHost<NotebookApp>) -> Result<(), String> {
    for _ in 0..MOST_WAITS_FOR_AN_ANSWER {
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        if host.app().search_is_answered() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_micros(100));
    }
    Err("a search was never answered".to_owned())
}

fn control_rect(host: &TestHost<NotebookApp>, role: Role, label: &str) -> Result<Rect, String> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.role == role && description.label == label)
        .map(|description| description.rect)
        .ok_or_else(|| format!("no {role:?} labelled {label} shows"))
}

fn click(host: &mut TestHost<NotebookApp>, rect: Rect) {
    let middle = Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    );
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        host.send_pointer(PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position: middle,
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
        if host.refresh().is_none() {
            return;
        }
    }
}
