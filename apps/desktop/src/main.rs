//! The Notebook Rust program for Linux and macOS.
//!
//! `notebook-desktop [library-file]` opens the library file named, or else the one in the app's own data folder,
//! and shows its notebook in a window, on the Linux host or the native macOS host. It never opens a file inside
//! another app's data folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of
//! opening, for each key pressed and for each frame it presents, with the times, and for each frame how far a block
//! drifted, for measuring.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use geometry::Size;
use host::window::{WindowOptions, cache_folder, data_folder, emoji_font_file, run};
use notebook_app::{APP_IDENTIFIER, ProgramPlaces, ProgramApp};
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
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os(),
        ProgramPlaces {
            data_folder: data_folder(APP_IDENTIFIER).as_deref(),
            starter_library: None,
            emoji_font: emoji_font_file().as_deref(),
        },
        program_started,
    )?;
    let options = WindowOptions {
        title: WINDOW_TITLE.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log: opened.frame_log,
        cache_folder: cache_folder(APP_IDENTIFIER),
    };
    Ok(run(opened.logging_drift(), options)?)
}
