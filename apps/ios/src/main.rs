//! The Notebook program for iOS.
//!
//! `notebook-ios [library-file]` opens the library file named, or else the one in the app's own data folder inside
//! its container, first copying the starter library from the app's bundle there when the bundle holds one and the
//! data folder holds no library yet. It shows its notebook in the app's one scene. It never opens a file inside another app's data
//! folder. With `NOTEBOOK_FRAME_LOG` set, it writes a line to standard error for each step of opening and for each
//! frame it presents, with the times, for measuring. On any platform other than iOS it stops at once with an error.
//! Built with the feature `measuring`, it opens under the measuring screen of `host_ios::measuring`, and posts its
//! numbers to the listener `NOTEBOOK_MEASURING_LISTENER` named when it was built, or names when it runs.
//! The text input scenarios run `notebook-ios-scenarios` instead, which this program does not contain.

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use host_ios::{IosOptions, NotIos, bundle_folder, data_folder, emoji_font, run};
use notebook_app::{APP_IDENTIFIER, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME};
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
    let emoji_font = emoji_font();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os(),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_ref(),
        },
        program_started,
    )?;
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
    });
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: None,
    };
    Ok(run(opened.app, options))
}
