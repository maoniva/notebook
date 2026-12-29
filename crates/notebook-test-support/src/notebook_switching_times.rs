use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use geometry::Rect;
use host_test::TestHost;
use interface_kit::{ControlId, DescribesControls, Role};
use notebook_app::NotebookApp;
use notebook_store::{StorageAnswer, StorageRequest};
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::refuse_protected_data_folder;
use crate::recipe::Recipe;
use crate::timing_host::{FRAME_INTERVAL, click, open_app, settle};

const SWITCHES: u32 = 40;
const NOTEBOOK_SWITCHER: ControlId = ControlId::new("notebook switcher", 0);
const RANDOM_SEED: u64 = 129;

/// Times switching notebooks in the library file at `library_file`, in a 1200 by 900 window of the test host with
/// the notes sidebar open, as `measure-notebook-switching` does.
///
/// It first writes the small generated library's notebook into the file beside what it holds, which sorts after the
/// large generated library's, so the app opens in the large one. Then it switches between the two 40 times through
/// the notebook switcher: it presses the switcher to open its menu, lets it settle, and presses and releases the other
/// notebook's item, writing `switch notebook: notes=.. ms=..` for each: how many notes the notebook switched into
/// holds, and the press, the release and the frame after them, with the save and the read of the other notebook the
/// app waits for.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, when the notebook switcher
/// or the other notebook's item in its menu never shows, or when the step timed for a switch draws no frame or one
/// that does not show the other notebook.
pub fn time_notebook_switching(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    add_second_notebook(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    let mut other_name = Recipe::SMALL.notebook_name.to_owned();
    for _ in 0..SWITCHES {
        let (switcher, current_name) = notebook_switcher(&host)?;
        click(&mut host, switcher);
        settle(&mut host);
        let (other, notes) = notebook_menu_item(&host, &other_name)?;
        let started = Instant::now();
        click(&mut host, other);
        host.advance_time(FRAME_INTERVAL);
        let drew_a_frame = host.refresh().is_some();
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        if !drew_a_frame {
            return Err(format!(
                "pressing {other_name} in the notebook switcher's menu drew no frame"
            ));
        }
        let (_, switched_into) = notebook_switcher(&host)?;
        if switched_into != other_name {
            return Err(format!(
                "the frame after pressing {other_name} in the notebook switcher's menu showed {switched_into}"
            ));
        }
        settle(&mut host);
        writeln!(out, "switch notebook: notes={notes} ms={milliseconds:.3}")
            .map_err(|error| error.to_string())?;
        other_name = current_name;
    }
    Ok(())
}

fn notebook_switcher(host: &TestHost<NotebookApp>) -> Result<(Rect, String), String> {
    let descriptions = host.app().control_descriptions();
    let switcher = descriptions
        .as_slice()
        .iter()
        .find(|description| description.id == NOTEBOOK_SWITCHER)
        .ok_or_else(|| "no notebook switcher shows".to_owned())?;
    Ok((switcher.rect, switcher.label.clone()))
}

fn notebook_menu_item(host: &TestHost<NotebookApp>, name: &str) -> Result<(Rect, u64), String> {
    let descriptions = host.app().control_descriptions();
    let item = descriptions
        .as_slice()
        .iter()
        .find(|description| description.role == Role::MenuItem && description.label == name)
        .ok_or_else(|| format!("no menu item {name} shows"))?;
    let notes = item
        .value
        .as_deref()
        .and_then(|value| value.split_whitespace().next()?.parse().ok())
        .ok_or_else(|| format!("the menu item {name} counts no notes: {:?}", item.value))?;
    Ok((item.rect, notes))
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
