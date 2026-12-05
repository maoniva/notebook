//! The measuring build of the Notebook program for iOS, installed as `com.maoniva.notebook.measuring` beside the app
//! and never over it (`docs/installing.md`, "The measuring build").
//!
//! `notebook-ios-measuring` opens the library in its own data folder inside its container, first copying the starter
//! library from its bundle there when the data folder holds none, and takes no library file named: it opens only the
//! generated library it carries. It shows the notebook under the measuring screen of `ios-measuring`, and posts what
//! it measures to the listener `NOTEBOOK_MEASURING_LISTENER` named when it was built or names when it runs. With
//! `NOTEBOOK_MEASURING_STARTS_ITSELF` set, it starts the pass that drives itself with no touch, as in the simulator.
//! `NOTEBOOK_FIRST_USE` names the arrangement for a first use, as for `notebook-ios`, and `NOTEBOOK_FRAME_LOG` writes
//! the frame log. It syncs nothing. On any platform other than iOS it stops at once with an error.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{FirstUse, IosOptions, NotIos, bundle_folder, data_folder, emoji_font, run};
use notebook_app::{APP_IDENTIFIER, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME};
use notebook_measuring_build::{MeasuringOptions, measuring_scene_watcher};
use notebook_store_sqlite::start_storage_thread;

const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
const LISTENER_VARIABLE: &str = "NOTEBOOK_MEASURING_LISTENER";
const STARTS_ITSELF_VARIABLE: &str = "NOTEBOOK_MEASURING_STARTS_ITSELF";
const DEFAULT_LISTENER: &str = "127.0.0.1:47490";

fn main() -> ExitCode {
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-measuring: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-measuring: {error}"),
    }
    ExitCode::FAILURE
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os().take(1),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_ref(),
        },
        program_started,
    )?;
    let first_use_arrangement =
        std::env::var(FIRST_USE_VARIABLE).unwrap_or_else(|_| FirstUse::KEPT_ARRANGEMENT.to_owned());
    let first_use = FirstUse::arrangement_named(&first_use_arrangement, opened.app.font_data())
        .ok_or_else(|| format!("{FIRST_USE_VARIABLE} names no arrangement for a first use"))?;
    let scene_watcher = measuring_scene_watcher(MeasuringOptions {
        listener: std::env::var(LISTENER_VARIABLE).unwrap_or_else(|_| {
            option_env!("NOTEBOOK_MEASURING_LISTENER")
                .unwrap_or(DEFAULT_LISTENER)
                .to_owned()
        }),
        build: option_env!("NOTEBOOK_MEASURING_BUILD")
            .unwrap_or("a build that was not named")
            .to_owned(),
        starts_itself: std::env::var_os(STARTS_ITSELF_VARIABLE).is_some(),
        first_use: first_use_arrangement,
        program_started,
    });
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: Some(scene_watcher),
        first_use,
    };
    Ok(run(opened.app, options))
}
