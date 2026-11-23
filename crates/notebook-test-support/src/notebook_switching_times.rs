use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use geometry::{Point, Rect, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_test::{TestHost, linux_desktop_state};
use interface_kit::{DescribesControls, Role};
use notebook_app::{NotebookApp, wall_clock};
use notebook_store::{Save, StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread;

use crate::recipe::Recipe;

const WINDOW: Size = Size::new(1200.0, 900.0);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const SWITCHES: u32 = 40;
const RANDOM_SEED: u64 = 129;

/// Times switching notebooks in the library file at `library_file`, in a 1200 by 900 window of the test host with
/// the notes sidebar open, as `measure-notebook-switching` does.
///
/// It first writes the small generated library's notebook into the file beside what it holds, which sorts after the
/// large generated library's, so the app opens in the large one. Then it switches between the two 40 times through
/// the notebook switcher: it presses the switcher to open its menu, lets it settle, and presses and releases the other
/// notebook's item, writing `switch notebook: ms=..` for each: the press, the release and the frame after them, with
/// the save and the read of the other notebook the app waits for.
///
/// # Errors
///
/// Returns why when storage fails or the notebook switcher or its menu never shows.
pub fn time_notebook_switching(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    add_second_notebook(&library_file)?;
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file, wall_clock(), RANDOM_SEED);
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    settle(&mut host);
    for _ in 0..SWITCHES {
        let switcher = control_rect(&host, Role::MenuButton, None)?;
        click(&mut host, switcher);
        settle(&mut host);
        let other = control_rect(&host, Role::MenuItem, Some(false))?;
        let started = Instant::now();
        click(&mut host, other);
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        writeln!(out, "switch notebook: ms={milliseconds:.3}").map_err(|error| error.to_string())?;
        settle(&mut host);
    }
    Ok(())
}

fn add_second_notebook(library_file: &std::path::Path) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let ask = |request| {
        storage
            .send(notebook_store::RequestNumber(1), request)
            .map_err(|_| "the storage thread ended".to_owned())?;
        storage
            .wait_for_reply()
            .ok_or_else(|| "the storage thread ended".to_owned())?
            .answer
            .map_err(|error| error.to_string())
    };
    ask(StorageRequest::Open(library_file.to_path_buf()))?;
    let save: Save = Recipe::SMALL.content();
    match ask(StorageRequest::Save(Box::new(save)))? {
        StorageAnswer::Saved => {}
        other => return Err(format!("storage answered {other:?} to a save")),
    }
    ask(StorageRequest::Close)?;
    Ok(())
}

/// Where the control of `role` lies; for a menu item, the one that is checked when `checked` says so, or not.
fn control_rect(host: &TestHost<NotebookApp>, role: Role, checked: Option<bool>) -> Result<Rect, String> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| {
            description.role == role
                && checked.is_none_or(|checked| {
                    description.states.contains(interface_kit::ControlState::On) == checked
                })
        })
        .map(|description| description.rect)
        .ok_or_else(|| format!("no {role:?} shows"))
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
