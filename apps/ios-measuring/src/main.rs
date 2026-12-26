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
//!
//! With the feature `layer-switches`, which only `tools/layer-scenarios-simulator.sh` and `tools/share-iphone.sh
//! --measuring` turn on (`docs/architecture.md`, rule 31), its arguments are the switches of frame layers `FrameLayerSwitches` takes,
//! and with `NOTEBOOK_MEASURING_LAYER_SCENARIOS` set the pass that drives itself is over the scenarios of frame layers
//! (`docs/tasks.md`).
//!
//! With the feature `ganesh-comparison` or `graphite-comparison` it first runs the Graphite comparison's section
//! (`notebook-graphite-comparison`): the app's real frame of the starter library it carries, drawn off the screen
//! with that engine, its report written to standard error. Built with `graphite-comparison` and no default
//! features, it runs that section alone and stops, since the app draws with Ganesh and no build holds both engines.

#[cfg(feature = "measuring")]
use std::error::Error;
use std::process::ExitCode;
#[cfg(feature = "measuring")]
use std::time::Instant;

#[cfg(all(feature = "measuring", not(feature = "layer-switches")))]
use host_ios::run;
#[cfg(feature = "measuring")]
use host_ios::{
    FirstUse, FirstUseArrangement, IosOptions, NotIos, bundle_folder, data_folder, emoji_font,
    system_font_files,
};
#[cfg(feature = "measuring")]
use notebook_app::{APP_IDENTIFIER, ProgramApp, ProgramPlaces, STARTER_LIBRARY_FILE_NAME};
#[cfg(any(feature = "ganesh-comparison", feature = "graphite-comparison"))]
use notebook_graphite_comparison::compare_engine_on_starter_library;
#[cfg(feature = "layer-switches")]
use notebook_measuring_build::LaunchLayerSwitches;
#[cfg(feature = "measuring")]
use notebook_measuring_build::MeasuringOptions;
#[cfg(all(feature = "measuring", not(feature = "layer-switches")))]
use notebook_measuring_build::measuring_scene_watcher;
#[cfg(feature = "measuring")]
use notebook_store_sqlite::start_storage_thread;

#[cfg(any(feature = "ganesh-comparison", feature = "graphite-comparison"))]
const COMPARED_FRAMES: usize = 100;

fn main() -> ExitCode {
    #[cfg(any(feature = "ganesh-comparison", feature = "graphite-comparison"))]
    if let Err(error) = compare_engine_on_starter_library(COMPARED_FRAMES, &mut std::io::stderr()) {
        eprintln!("notebook-ios-measuring: the Graphite comparison: {error}");
        return ExitCode::FAILURE;
    }
    open_notebook()
}

#[cfg(feature = "measuring")]
fn open_notebook() -> ExitCode {
    match open_measured_notebook() {
        Ok(not_ios) => eprintln!("notebook-ios-measuring: {not_ios}"),
        Err(error) => eprintln!("notebook-ios-measuring: {error}"),
    }
    ExitCode::FAILURE
}

#[cfg(not(feature = "measuring"))]
const fn open_notebook() -> ExitCode {
    ExitCode::SUCCESS
}

#[cfg(feature = "measuring")]
const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
#[cfg(feature = "measuring")]
const LISTENER_VARIABLE: &str = "NOTEBOOK_MEASURING_LISTENER";
#[cfg(feature = "measuring")]
const STARTS_ITSELF_VARIABLE: &str = "NOTEBOOK_MEASURING_STARTS_ITSELF";
#[cfg(feature = "measuring")]
const DEFAULT_LISTENER: &str = "127.0.0.1:47490";

#[cfg(feature = "measuring")]
fn open_measured_notebook() -> Result<NotIos, Box<dyn Error>> {
    let program_started = Instant::now();
    #[cfg(feature = "layer-switches")]
    let layer_switches = LaunchLayerSwitches::among(std::env::args_os().skip(1).collect())?;
    let data_folder = data_folder(APP_IDENTIFIER);
    let emoji_font = emoji_font();
    let system_font_files = system_font_files();
    let starter_library = bundle_folder().map(|bundle| bundle.join(STARTER_LIBRARY_FILE_NAME));
    let opened = ProgramApp::open(
        start_storage_thread()?,
        std::env::args_os().take(1),
        ProgramPlaces {
            data_folder: data_folder.as_deref(),
            starter_library: starter_library.as_deref(),
            emoji_font: emoji_font.as_ref(),
            system_font_files: system_font_files.as_ref(),
        },
        program_started,
    )?;
    let first_use_arrangement = match std::env::var(FIRST_USE_VARIABLE) {
        Ok(name) => FirstUseArrangement::named(&name)
            .ok_or_else(|| format!("{FIRST_USE_VARIABLE} names no arrangement for a first use"))?,
        Err(_) => FirstUseArrangement::KEPT,
    };
    let first_use = FirstUse::arranged(first_use_arrangement);
    let measuring_options = MeasuringOptions {
        listener: std::env::var(LISTENER_VARIABLE).unwrap_or_else(|_| {
            option_env!("NOTEBOOK_MEASURING_LISTENER")
                .unwrap_or(DEFAULT_LISTENER)
                .to_owned()
        }),
        build: option_env!("NOTEBOOK_MEASURING_BUILD")
            .unwrap_or("a build that was not named")
            .to_owned(),
        starts_itself: std::env::var_os(STARTS_ITSELF_VARIABLE).is_some(),
        first_use: first_use_arrangement.name().to_owned(),
        layer_switches: String::new(),
        program_started,
    };
    #[cfg(feature = "layer-switches")]
    let scene_watcher = layer_switches.scene_watcher(measuring_options);
    #[cfg(not(feature = "layer-switches"))]
    let scene_watcher = measuring_scene_watcher(measuring_options);
    let options = IosOptions {
        frame_log: opened.frame_log,
        scene_watcher: Some(scene_watcher),
        first_use,
    };
    #[cfg(feature = "layer-switches")]
    return Ok(layer_switches.run(opened.app, options));
    #[cfg(not(feature = "layer-switches"))]
    Ok(run(opened.app, options))
}
