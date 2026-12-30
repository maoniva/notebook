//! The Notebook program for iOS that the text input scenarios install (`tools/ios-scenarios/`), as
//! `com.maoniva.notebook.scenarios`, beside the app and never over it.
//!
//! `notebook-ios-scenarios [library-file]` opens and shows its notebook as `notebook-ios` does. With
//! `NOTEBOOK_SCENARIO` set, a text input scenario drives it through Darwin notifications, and with
//! `NOTEBOOK_TEXT_VIEW_REFERENCE` naming a text file as well, it shows that text in the platform's own `UITextView`
//! in place of the notebook, for the scenario to compare with; with `NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD` set
//! too, that text view ends at the top of the keyboard. With `NOTEBOOK_SCENARIO_SHEET` set, a platform sheet with a
//! button and a slider shows over the notebook. With `NOTEBOOK_SCENARIO_SETTINGS_IN_OUR_PANEL` set, the settings show in
//! the kit's panel and not in the platform's sheet. With `NOTEBOOK_SCENARIO_CLOCK_MOVED_ON` naming a file, the app's clock
//! runs ahead by the seconds in it, so that a scenario checks a long time away without waiting. With
//! `NOTEBOOK_SYNC_SERVER` naming a sync server's address, in any build, it syncs its library with that server on a sync
//! thread of its own through the test key stores `com.maoniva.notebook.test-library-key` and `…test-device-key`, never
//! the app's, so that the iPhone can be checked syncing beside the app. With `NOTEBOOK_MEASURE_SLICE_WRITING` set, it
//! opens no window: it times writing remote changes of 4, 8, 16 and 32 blocks to `slice-writing.sqlite` in its data
//! folder, as `measure-slice-writing` does, writes each line to standard error and exits. `NOTEBOOK_FIRST_USE` names
//! the arrangement for a first use, `nothing` or `warm-up`, as for `notebook-ios`; with none it warms up with nothing.
//! On any platform other than iOS it stops at once with an error.

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{
    FirstUse, FirstUseArrangement, IosOptions, NotIos, bundle_folder, data_folder, emoji_font, run,
    system_font_files,
};
use host_ios_scenarios::{AppBehindSheet, Scenario, clock_moved_on, scene_watcher};
use notebook_app::{
    APP_IDENTIFIER, KeyStoreServices, NotebookApp, ProgramApp, ProgramPlaces,
    STARTER_LIBRARY_FILE_NAME, wall_clock,
};
use notebook_model::Time;
use notebook_store::PartWorkSender;
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_contract::SyncEngine;
use notebook_sync_net::{
    ProgramSyncRefused, SERVER_ADDRESS_VARIABLE, SYNC_FILE_PART, SyncServerAddress, SystemClock,
    start_sync_thread,
};
use notebook_test_support::report_slice_writes;

const SCENARIO_VARIABLE: &str = "NOTEBOOK_SCENARIO";
const TEXT_VIEW_REFERENCE_VARIABLE: &str = "NOTEBOOK_TEXT_VIEW_REFERENCE";
const TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE: &str =
    "NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD";
const MEASURE_SLICE_WRITING_VARIABLE: &str = "NOTEBOOK_MEASURE_SLICE_WRITING";
const CLOCK_MOVED_ON_VARIABLE: &str = "NOTEBOOK_SCENARIO_CLOCK_MOVED_ON";
const SHEET_VARIABLE: &str = "NOTEBOOK_SCENARIO_SHEET";
const SETTINGS_IN_OUR_PANEL_VARIABLE: &str = "NOTEBOOK_SCENARIO_SETTINGS_IN_OUR_PANEL";
const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";

fn main() -> ExitCode {
    if std::env::var_os(MEASURE_SLICE_WRITING_VARIABLE).is_some() {
        return report_slice_writes(
            data_folder(APP_IDENTIFIER).as_deref(),
            "notebook-ios-scenarios",
        );
    }
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-scenarios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-scenarios: {error}"),
    }
    ExitCode::FAILURE
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font();
    let system_font_files = system_font_files();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])?;
    let sync_engine = start_sync_with_the_address_in_the_environment(part_work)?;
    let (opened, sync_refused) = ProgramApp::open(
        storage,
        std::env::args_os(),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_ref(),
            system_font_files: system_font_files.as_ref(),
        },
        program_started,
    )?
    .syncing_through(sync_engine, KeyStoreServices::of_tests());
    if let Some(refused) = sync_refused {
        eprintln!("notebook-ios-scenarios: {refused}");
    }
    let app =
        with_settings_where_the_scenario_wants_them(with_a_clock_the_scenario_moves_on(opened.app));
    let first_use =
        match std::env::var(FIRST_USE_VARIABLE) {
            Ok(name) => FirstUse::arranged(FirstUseArrangement::named(&name).ok_or_else(|| {
                format!("{FIRST_USE_VARIABLE} names no arrangement for a first use")
            })?),
            Err(_) => FirstUse::default(),
        };
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: scenario()?.map(scene_watcher),
        first_use,
    };
    if std::env::var_os(SHEET_VARIABLE).is_some() {
        return Ok(run(AppBehindSheet::new(app), options));
    }
    Ok(run(app, options))
}

fn with_a_clock_the_scenario_moves_on(app: NotebookApp) -> NotebookApp {
    match std::env::var_os(CLOCK_MOVED_ON_VARIABLE).map(PathBuf::from) {
        Some(file) if !app.clock_stands_still() => app.with_wall_clock(move |_| {
            let moved_on = i64::try_from(clock_moved_on(&file).as_millis()).unwrap_or(0);
            Time::from_unix_millis(wall_clock().unix_millis().saturating_add(moved_on))
        }),
        _ => app,
    }
}

fn with_settings_where_the_scenario_wants_them(app: NotebookApp) -> NotebookApp {
    if std::env::var_os(SETTINGS_IN_OUR_PANEL_VARIABLE).is_some() {
        app.with_settings_in_our_panel_on_ios()
    } else {
        app
    }
}

fn start_sync_with_the_address_in_the_environment(
    part_work: PartWorkSender,
) -> Result<Option<SyncEngine>, ProgramSyncRefused> {
    let Ok(address) = std::env::var(SERVER_ADDRESS_VARIABLE) else {
        return Ok(None);
    };
    let address = SyncServerAddress::parse(&address).map_err(ProgramSyncRefused::Address)?;
    start_sync_thread(address, part_work, SystemClock)
        .map(Some)
        .map_err(ProgramSyncRefused::Thread)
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
