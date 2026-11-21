//! The Notebook Rust program for iOS.
//!
//! `notebook-ios [library-file]` opens the library file named, or else the one in the app's own data folder inside
//! its container, first copying the starter library from the app's bundle there when the bundle holds one and the
//! data folder holds no library yet. It shows its notebook in the app's one scene. It never opens a file inside another app's data
//! folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of opening and for each
//! frame it presents, with the times, for measuring. With `NOTEBOOK_SCENARIO` set, a text input scenario drives it
//! (`tools/ios-scenarios/`), and with `NOTEBOOK_TEXT_VIEW_REFERENCE` naming a text file as well, it shows that text in
//! the platform's own `UITextView` in place of the notebook, for the scenario to compare with. On any platform other
//! than iOS it stops at once with an error.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host::ios::{IosOptions, NotIos, Scenario, bundle_folder, data_folder, run};
use notebook_app::{
    APP_IDENTIFIER, LibraryPlaces, ProgramApp, STARTER_LIBRARY_FILE_NAME, text_input_scenario,
};
use notebook_store_sqlite::start_storage_thread;

fn main() -> ExitCode {
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios: {error}"),
    }
    ExitCode::FAILURE
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os(),
        LibraryPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
        },
        program_started,
    )?;
    let options = IosOptions {
        frame_log: opened.frame_log,
        scenario: text_input_scenario()?.map(|scenario| Scenario {
            notification_prefix: scenario.notification_prefix,
            text_view_reference: scenario.text_view_reference,
            text_view_reference_above_keyboard: scenario.text_view_reference_above_keyboard,
        }),
    };
    Ok(run(opened.app, options))
}
