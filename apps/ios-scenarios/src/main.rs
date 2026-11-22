//! The Notebook Rust program for iOS that the text input scenarios install (`tools/ios-scenarios/`), as
//! `com.avinoam.notebook-rust.scenarios`, beside the app and never over it.
//!
//! `notebook-ios-scenarios [library-file]` opens and shows its notebook as `notebook-ios` does. With
//! `NOTEBOOK_SCENARIO` set, a text input scenario drives it through Darwin notifications, and with
//! `NOTEBOOK_TEXT_VIEW_REFERENCE` naming a text file as well, it shows that text in the platform's own `UITextView`
//! in place of the notebook, for the scenario to compare with; with `NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD` set
//! too, that text view ends at the top of the keyboard. On any platform other than iOS it stops at once with an
//! error.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{IosOptions, NotIos, bundle_folder, data_folder, emoji_font_file, run};
use host_ios_scenarios::{Scenario, scene_watcher};
use notebook_app::{APP_IDENTIFIER, ProgramPlaces, ProgramApp, STARTER_LIBRARY_FILE_NAME};
use notebook_store_sqlite::start_storage_thread;

const SCENARIO_VARIABLE: &str = "NOTEBOOK_SCENARIO";
const TEXT_VIEW_REFERENCE_VARIABLE: &str = "NOTEBOOK_TEXT_VIEW_REFERENCE";
const TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE: &str =
    "NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD";

fn main() -> ExitCode {
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-scenarios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-scenarios: {error}"),
    }
    ExitCode::FAILURE
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font_file();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os(),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_deref(),
        },
        program_started,
    )?;
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: scenario()?.map(scene_watcher),
    };
    Ok(run(opened.app, options))
}

fn scenario() -> std::io::Result<Option<Scenario>> {
    if std::env::var_os(SCENARIO_VARIABLE).is_none() {
        return Ok(None);
    }
    let text_view_reference = std::env::var_os(TEXT_VIEW_REFERENCE_VARIABLE)
        .map(std::fs::read_to_string)
        .transpose()?;
    Ok(Some(Scenario {
        notification_prefix: format!("{APP_IDENTIFIER}.scenario."),
        text_view_reference,
        text_view_reference_above_keyboard: std::env::var_os(
            TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE,
        )
        .is_some(),
    }))
}
