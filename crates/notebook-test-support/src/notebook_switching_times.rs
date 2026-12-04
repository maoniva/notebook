use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use interface_kit::{ControlState, Role};
use notebook_store::{StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::refuse_protected_data_folder;
use crate::recipe::Recipe;
use crate::timing_host::{FRAME_INTERVAL, click, control_rect, open_app, settle};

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
/// Returns why when the library file lies in a protected data folder, when storage fails or the notebook switcher or its menu never shows.
pub fn time_notebook_switching(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    add_second_notebook(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    for _ in 0..SWITCHES {
        let switcher = control_rect(&host, "notebook switcher", |description| {
            description.role == Role::MenuButton
        })?;
        click(&mut host, switcher);
        settle(&mut host);
        let other = control_rect(&host, "other notebook's menu item", |description| {
            description.role == Role::MenuItem && !description.states.contains(ControlState::On)
        })?;
        let started = Instant::now();
        click(&mut host, other);
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        writeln!(out, "switch notebook: ms={milliseconds:.3}")
            .map_err(|error| error.to_string())?;
        settle(&mut host);
    }
    Ok(())
}

fn add_second_notebook(library_file: &std::path::Path) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let ask = |request| {
        storage
            .send(notebook_store::RequestNumber(1), request)
            .map_err(|_ended| "the storage thread ended".to_owned())?;
        storage
            .wait_for_reply()
            .ok_or_else(|| "the storage thread ended".to_owned())?
            .answer
            .map_err(|error| error.to_string())
    };
    ask(StorageRequest::Open(library_file.to_path_buf()))?;
    let save = Recipe::SMALL.content();
    match ask(StorageRequest::Save(Box::new(save)))? {
        StorageAnswer::Saved => {}
        other => return Err(format!("storage answered {other:?} to a save")),
    }
    ask(StorageRequest::Close)?;
    Ok(())
}
