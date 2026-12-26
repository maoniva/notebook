//! The Notebook program for Linux and macOS.
//!
//! `notebook-desktop [library-file]` opens the library file named, or else the one in the app's own data folder,
//! and shows its notebook in a window, on the Linux host or the native macOS host. It never opens a file inside
//! another app's data folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of
//! opening, for each key pressed and for each frame it presents, with the times, and for each frame how far a block
//! drifted, for measuring. With `NOTEBOOK_KEY_STORE_CHECK` set, it opens no library and no window: it writes a
//! throwaway key through the host's key store, reads it back and deletes it, writes each call and its answer to
//! standard error without the key's bytes, and exits with success when every answer was right. With
//! `NOTEBOOK_PROCESSOR_FRAME` naming a file, the Linux host also draws each frame it presents on the processor, with
//! the renderer that draws stored images, and writes it there as a PNG, for `livetree task end-to-end` to store as a
//! stored image. With a sync server's
//! address, `NOTEBOOK_SYNC_SERVER` in a developer build or the one built in, it syncs the library with the server on a
//! sync thread of its own, joining the oldest library whose key the host's key store holds, or starting one: through
//! the test key stores `com.maoniva.notebook.test-library-key` and `…test-device-key` with an address from
//! `NOTEBOOK_SYNC_SERVER`, and through the app's own only with the one built in.
//!
//! Built with the feature `layer-switches`, as `livetree task layer-scenarios` builds it on Linux and a person
//! may build it by hand on the Mac, it also takes the switches of frame layers as options
//! ([`notebook_app::FrameLayerSwitches`]).

use std::error::Error;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use geometry::Size;
#[cfg(not(feature = "layer-switches"))]
use host::window::run;
use host::window::{
    FirstUse, FirstUseArrangement, WindowOptions, cache_folder, check_key_store, data_folder,
    emoji_font, system_font_files,
};
#[cfg(feature = "layer-switches")]
use host::window::{FrameLayerDrawing, run_measuring_layers};
#[cfg(feature = "layer-switches")]
use notebook_app::FrameLayerSwitches;
use notebook_app::{APP_IDENTIFIER, KeyStoreServices, ProgramApp, ProgramPlaces};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_net::{ProgramSync, SYNC_FILE_PART, start_program_sync};

const WINDOW_TITLE: &str = "Notebook";
const WINDOW_SIZE: Size = Size::new(1200.0, 900.0);
const KEY_STORE_CHECK_VARIABLE: &str = "NOTEBOOK_KEY_STORE_CHECK";
const PROCESSOR_FRAME_VARIABLE: &str = "NOTEBOOK_PROCESSOR_FRAME";
const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";

fn main() -> ExitCode {
    if std::env::var_os(KEY_STORE_CHECK_VARIABLE).is_some() {
        return check_key_store(
            data_folder(APP_IDENTIFIER).as_deref(),
            &KeyStoreServices::of_tests().library_keys_store(),
        )
        .report("notebook-desktop");
    }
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
    let arguments: Vec<OsString> = std::env::args_os().collect();
    #[cfg(feature = "layer-switches")]
    let (arguments, switches) = FrameLayerSwitches::taken_from_arguments(arguments)?;
    let data_folder = data_folder(APP_IDENTIFIER);
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])?;
    let sync = start_program_sync(part_work).unwrap_or_else(|refused| {
        eprintln!("notebook-desktop: {refused}");
        None
    });
    let key_store_services = KeyStoreServices::for_program(
        sync.as_ref()
            .is_some_and(ProgramSync::has_a_developers_address),
    );
    let (opened, sync_refused) = ProgramApp::open(
        storage,
        arguments,
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: None,
            emoji_font: emoji_font().as_ref(),
            system_font_files: system_font_files().as_ref(),
        },
        program_started,
    )?
    .syncing_through(sync.map(|sync| sync.engine), key_store_services);
    if let Some(refused) = sync_refused {
        eprintln!("notebook-desktop: {refused}");
    }
    let first_use_arrangement = match std::env::var(FIRST_USE_VARIABLE) {
        Ok(name) => FirstUseArrangement::named(&name)
            .ok_or_else(|| format!("{FIRST_USE_VARIABLE} names no arrangement for a first use"))?,
        Err(_) => FirstUseArrangement::KEPT,
    };
    let first_use = FirstUse::arranged(first_use_arrangement);
    let options = WindowOptions {
        title: WINDOW_TITLE.to_owned(),
        surface_size: WINDOW_SIZE,
        frame_log: opened.frame_log,
        cache_folder: cache_folder(APP_IDENTIFIER),
        first_use,
        data_folder,
        processor_frame_file: std::env::var_os(PROCESSOR_FRAME_VARIABLE).map(PathBuf::from),
    };
    #[cfg(feature = "layer-switches")]
    run_measuring_layers(
        ProgramApp {
            app: opened.app.with_layers_off(switches.layers_off),
            ..opened
        }
        .logging_drift(),
        options,
        FrameLayerDrawing::of_switches(switches.straight_through, switches.band_length),
    )?;
    #[cfg(not(feature = "layer-switches"))]
    run(opened.logging_drift(), options)?;
    Ok(())
}
