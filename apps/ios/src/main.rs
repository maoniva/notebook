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
//! The text input scenarios run `notebook-ios-scenarios` instead, which this program does not contain.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{IosOptions, NotIos, bundle_folder, check_key_store, data_folder, emoji_font, run};
use notebook_app::{
    APP_IDENTIFIER, KeyStoreServices, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_net::{AddressSource, SYNC_FILE_PART, start_program_sync};

const KEY_STORE_CHECK_VARIABLE: &str = "NOTEBOOK_KEY_STORE_CHECK";

fn main() -> ExitCode {
    if std::env::var_os(KEY_STORE_CHECK_VARIABLE).is_some() {
        return check_the_key_store();
    }
    match open_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios: {not_ios}"),
        Err(error) => eprintln!("notebook-ios: {error}"),
    }
    ExitCode::FAILURE
}

fn check_the_key_store() -> ExitCode {
    match check_key_store() {
        Ok(check) => {
            for line in check.lines() {
                eprintln!("notebook-ios: key store check: {line}");
            }
            let verdict = if check.passed { "passed" } else { "failed" };
            eprintln!("notebook-ios: key store check {verdict}");
            if check.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(not_ios) => {
            eprintln!("notebook-ios: {not_ios}");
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
    let sync = start_program_sync(part_work).unwrap_or_else(|refused| {
        eprintln!("notebook-ios: {refused}");
        None
    });
    let key_store_services = match sync.as_ref().map(|sync| sync.address_source) {
        Some(AddressSource::TheEnvironment) => KeyStoreServices::of_tests(),
        Some(AddressSource::BuiltIn) | None => KeyStoreServices::of_the_app(),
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
    .syncing_through(sync.map(|sync| sync.engine), key_store_services);
    if let Some(refused) = sync_refused {
        eprintln!("notebook-ios: {refused}");
    }
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: None,
    };
    Ok(run(opened.app, options))
}
