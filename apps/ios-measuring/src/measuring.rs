//! The measuring build itself: the app under the measuring screen, posting what it measures.

use std::error::Error;
use std::time::Instant;

use host_ios::{FirstUse, IosOptions, NotIos, bundle_folder, data_folder, emoji_font, run};
use notebook_app::{APP_IDENTIFIER, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME};
use notebook_measuring_build::{MeasuringOptions, measuring_scene_watcher};
use notebook_store_sqlite::start_storage_thread;

const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
const LISTENER_VARIABLE: &str = "NOTEBOOK_MEASURING_LISTENER";
const STARTS_ITSELF_VARIABLE: &str = "NOTEBOOK_MEASURING_STARTS_ITSELF";
const DEFAULT_LISTENER: &str = "127.0.0.1:47490";

pub fn open_notebook() -> Result<NotIos, Box<dyn Error>> {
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
