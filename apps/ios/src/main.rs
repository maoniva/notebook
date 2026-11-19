//! The Notebook Rust program for iOS.
//!
//! `notebook-ios [library-file]` opens the library file named, or else the one in the app's own data folder inside
//! its container, and shows its notebook in the app's one scene. It never opens a file inside another app's data
//! folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of opening and for each
//! frame it presents, with the times, for measuring. On any platform other than iOS it stops at once with an error.

use std::collections::hash_map::RandomState;
use std::error::Error;
use std::hash::BuildHasher;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use host::ios::{IosOptions, data_folder, run};
use notebook_app::{APP_IDENTIFIER, NotebookApp, named_library_file, prepare_library_file};
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

fn main() -> ExitCode {
    let error = open_notebook().unwrap_or_else(|error| error);
    eprintln!("notebook-ios: {error}");
    ExitCode::FAILURE
}

fn open_notebook() -> Result<Box<dyn Error>, Box<dyn Error>> {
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
    let options = IosOptions {
        frame_log: std::env::var_os("NOTEBOOK_FRAME_LOG").map(|_| program_started),
    };
    Ok(Box::new(run(app, options)))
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
