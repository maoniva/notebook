//! The Notebook Rust program for Linux and macOS.
//!
//! `notebook-desktop [library-file]` opens the library file named, or else the one in the app's own data folder,
//! and shows its notebook in a window, on the Linux host or the native macOS host. It never opens a file inside
//! another app's data folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of
//! opening, for each key pressed and for each frame it presents, with the times, and for each frame how far a block
//! drifted, for measuring.

use std::collections::hash_map::RandomState;
use std::error::Error;
use std::hash::BuildHasher;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use geometry::Size;
use host::window::{WindowOptions, cache_folder, data_folder, run};
use host_contract::App;
use notebook_app::{
    APP_IDENTIFIER, DriftLog, NotebookApp, named_library_file, prepare_library_file,
};
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

const WINDOW_TITLE: &str = "Notebook Rust";
const WINDOW_SIZE: Size = Size::new(1200.0, 900.0);

fn main() -> ExitCode {
    match open_notebook() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("notebook-desktop: {error}");
            ExitCode::FAILURE
        }
    }
}

fn open_notebook() -> Result<(), Box<dyn Error>> {
    let program_started = Instant::now();
    let launch_time = wall_clock();
    let named = named_library_file(std::env::args_os())?;
    let library_file =
        prepare_library_file(data_folder(APP_IDENTIFIER).as_deref(), named.as_deref())?;
    let app = NotebookApp::new(
        start_storage_thread()?,
        library_file,
        launch_time,
        random_seed(),
    );
    let frame_log = std::env::var_os("NOTEBOOK_FRAME_LOG").map(|_| program_started);
    let app: Box<dyn App> = if frame_log.is_some() {
        Box::new(DriftLog::new(app, Box::new(std::io::stderr())))
    } else {
        Box::new(app)
    };
    let options = WindowOptions {
        title: WINDOW_TITLE.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log,
        cache_folder: cache_folder(APP_IDENTIFIER),
    };
    Ok(run(app, options)?)
}

fn random_seed() -> u64 {
    RandomState::new().hash_one(std::process::id())
}

fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}
