//! The Notebook program for iOS.
//!
//! `notebook-ios [library-file]` opens the library file named, or else the one in the app's own data folder inside
//! its container, first copying the starter library from the app's bundle there when the bundle holds one and the
//! data folder holds no library yet. It shows its notebook in the app's one scene. It never opens a file inside another app's data
//! folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of opening and for each
//! frame it presents, with the times, for measuring. With `NOTEBOOK_KEY_STORE_CHECK` set, it opens no library: it
//! writes a throwaway key through the key store, reads it back and deletes it, writes each call and its answer to
//! standard error without the key's bytes, and exits with success when every answer was right. With a sync server's
//! address, as `notebook-sync-net`'s `start_program_sync` finds it, it syncs the library with the server on a sync
//! thread of its own, joining the oldest library whose key iCloud Keychain holds, or starting one: through the test
//! key stores with an address from `NOTEBOOK_SYNC_SERVER` in a developer build, and through the app's own only with
//! the one built in. On any platform other than iOS it stops at once with an error.
//! `NOTEBOOK_FIRST_USE` names the arrangement for a first use, `nothing` or `warm-up-frame`, as on the Mac; with none
//! it takes the one the programs keep. Built with the feature `measuring`, as the measuring build installed as
//! `com.maoniva.notebook.measuring`, it opens under the measuring screen of `host_ios::measuring`, and posts what it
//! measures to the listener `NOTEBOOK_MEASURING_LISTENER` named when it was built or names when it runs; with
//! `NOTEBOOK_MEASURING_STARTS_ITSELF` set, it starts the pass that drives itself with no touch, as in the simulator.
//! The text input scenarios run `notebook-ios-scenarios` instead, which this program does not contain.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{
    FirstUse, IosOptions, NotIos, bundle_folder, check_key_store, data_folder, emoji_font, run,
};
use notebook_app::{
    APP_IDENTIFIER, KeyStoreServices, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_net::{ProgramSync, SYNC_FILE_PART, start_program_sync};

const KEY_STORE_CHECK_VARIABLE: &str = "NOTEBOOK_KEY_STORE_CHECK";
const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";

fn main() -> ExitCode {
    if std::env::var_os(KEY_STORE_CHECK_VARIABLE).is_some() {
        return match check_key_store(&KeyStoreServices::of_tests().library_keys_store()) {
            Ok(check) => check.report("notebook-ios"),
            Err(not_ios) => {
                eprintln!("notebook-ios: {not_ios}");
                ExitCode::FAILURE
            }
        };
    }
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios: {error}"),
    }
    ExitCode::FAILURE
}

fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])?;
    let sync = start_program_sync(part_work).unwrap_or_else(|refused| {
        eprintln!("notebook-ios: {refused}");
        None
    });
    let key_store_services = KeyStoreServices::for_program(
        sync.as_ref()
            .is_some_and(ProgramSync::has_a_developers_address),
    );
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
    .syncing_through(sync.map(|sync| sync.engine), key_store_services);
    if let Some(refused) = sync_refused {
        eprintln!("notebook-ios: {refused}");
    }
    let first_use_arrangement =
        std::env::var(FIRST_USE_VARIABLE).unwrap_or_else(|_| FirstUse::KEPT_ARRANGEMENT.to_owned());
    let first_use = FirstUse::arrangement_named(&first_use_arrangement, opened.app.font_data())
        .ok_or_else(|| format!("{FIRST_USE_VARIABLE} names no arrangement for a first use"))?;
    #[cfg(feature = "measuring")]
    host_ios::measuring::configure(host_ios::measuring::MeasuringOptions {
        listener: std::env::var("NOTEBOOK_MEASURING_LISTENER").unwrap_or_else(|_| {
            option_env!("NOTEBOOK_MEASURING_LISTENER")
                .unwrap_or("127.0.0.1:47490")
                .to_owned()
        }),
        build: option_env!("NOTEBOOK_MEASURING_BUILD")
            .unwrap_or("a build that was not named")
            .to_owned(),
        starts_itself: std::env::var_os("NOTEBOOK_MEASURING_STARTS_ITSELF").is_some(),
        first_use: first_use_arrangement,
        program_started,
    });
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: None,
        first_use,
    };
    Ok(run(opened.app, options))
}
