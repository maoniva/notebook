//! The Notebook Rust program for Linux and macOS.
//!
//! `notebook-desktop [library-file]` opens the library file named, or else the one in the app's own data folder,
//! and shows its notebook in a window. It never opens a file inside another app's data folder. With
//! `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of opening and for each frame it
//! presents, with the times, for measuring.

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use geometry::Size;
use host::desktop::{WindowOptions, data_folder, run};
use notebook_app::{APP_IDENTIFIER, NotebookApp, prepare_library_file};
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

const USAGE: &str = "usage: notebook-desktop [library-file]";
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
    let named = named_library_file()?;
    let library_file =
        prepare_library_file(data_folder(APP_IDENTIFIER).as_deref(), named.as_deref())?;
    let app = NotebookApp::new(start_storage_thread()?, library_file, launch_time);
    let options = WindowOptions {
        title: WINDOW_TITLE.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log: std::env::var_os("NOTEBOOK_FRAME_LOG").map(|_| program_started),
    };
    Ok(run(app, options)?)
}

fn named_library_file() -> Result<Option<PathBuf>, Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let named = arguments.next().map(PathBuf::from);
    if arguments.next().is_some() {
        return Err(USAGE.into());
    }
    Ok(named)
}

fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}
