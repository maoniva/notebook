//! The Notebook program for iOS that the text input scenarios install (`tools/ios-scenarios/`), as
//! `com.maoniva.notebook.scenarios`, beside the app and never over it.
//!
//! `notebook-ios-scenarios [library-file]` opens and shows its notebook as `notebook-ios` does. With
//! `NOTEBOOK_SCENARIO` set, a text input scenario drives it through Darwin notifications, and with
//! `NOTEBOOK_TEXT_VIEW_REFERENCE` naming a text file as well, it shows that text in the platform's own `UITextView`
//! in place of the notebook, for the scenario to compare with; with `NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD` set
//! too, that text view ends at the top of the keyboard. With `NOTEBOOK_SYNC_SERVER` naming a sync server's address,
//! in any build, it syncs its library with that server on a sync thread of its own through the test key stores
//! `com.maoniva.notebook.test-library-key` and `…test-device-key`, never the app's, so that the iPhone can be
//! checked syncing beside the app. With `NOTEBOOK_MEASURE_SLICE_WRITING` set, it opens no window: it times writing
//! remote changes of 4, 8, 16 and 32 blocks to `slice-writing.sqlite` in its data folder, as `measure-slice-writing`
//! does, writes each line to standard error and exits. On any platform other than iOS it stops at once with an
//! error.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{IosOptions, NotIos, bundle_folder, data_folder, emoji_font, run};
use host_ios_scenarios::{Scenario, scene_watcher};
use notebook_app::{
    APP_IDENTIFIER, KeyStoreServices, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_net::{
    SERVER_ADDRESS_VARIABLE, SYNC_FILE_PART, SyncServerAddress, start_sync_thread,
};
use notebook_test_support::time_slice_writes;

const SCENARIO_VARIABLE: &str = "NOTEBOOK_SCENARIO";
const TEXT_VIEW_REFERENCE_VARIABLE: &str = "NOTEBOOK_TEXT_VIEW_REFERENCE";
const TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE: &str =
    "NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD";
const MEASURE_SLICE_WRITING_VARIABLE: &str = "NOTEBOOK_MEASURE_SLICE_WRITING";
const SLICE_WRITING_LIBRARY_FILE_NAME: &str = "slice-writing.sqlite";

fn main() -> ExitCode {
    if std::env::var_os(MEASURE_SLICE_WRITING_VARIABLE).is_some() {
        return measure_slice_writing();
    }
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-scenarios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-scenarios: {error}"),
    }
    ExitCode::FAILURE
}

fn measure_slice_writing() -> ExitCode {
    let Some(data_folder) = data_folder(APP_IDENTIFIER) else {
        eprintln!("notebook-ios-scenarios: there is no data folder");
        return ExitCode::FAILURE;
    };
    let mut lines = Vec::new();
    let measured = time_slice_writes(
        data_folder.join(SLICE_WRITING_LIBRARY_FILE_NAME),
        &mut lines,
    );
    for line in String::from_utf8_lossy(&lines).lines() {
        eprintln!("notebook-ios-scenarios: {line}");
    }
    match measured {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("notebook-ios-scenarios: measure slice writing: {message}");
            ExitCode::FAILURE
        }
    }
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])?;
    let sync_engine = match std::env::var(SERVER_ADDRESS_VARIABLE) {
        Ok(address) => Some(start_sync_thread(
            SyncServerAddress::parse(&address)?,
            part_work,
        )?),
        Err(_unset) => None,
    };
    let (opened, sync_refused) = ProgramApp::open(
        storage,
        std::env::args_os(),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_ref(),
        },
        program_started,
    )?
    .syncing_through(sync_engine, KeyStoreServices::of_tests());
    if let Some(refused) = sync_refused {
        eprintln!("notebook-ios-scenarios: {refused}");
    }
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
