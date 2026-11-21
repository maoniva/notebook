use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use host_contract::App;
use notebook_model::Time;
use notebook_store::Storage;

use crate::{
    APP_IDENTIFIER, DriftLog, LibraryFileRefused, NotebookApp, named_library_file,
    place_starter_library, prepare_library_file,
};

/// The environment variable that asks a program for its frame log: a line on standard error for each step of opening
/// and for each frame presented, with the times, for measuring.
pub const FRAME_LOG_VARIABLE: &str = "NOTEBOOK_FRAME_LOG";

/// The environment variable that has the iOS program driven by a text input scenario (`tools/ios-scenarios/`).
pub const SCENARIO_VARIABLE: &str = "NOTEBOOK_SCENARIO";

/// The environment variable that names a text file the iOS program shows in the platform's own text view in place of
/// the notebook, for a scenario to compare with.
pub const TEXT_VIEW_REFERENCE_VARIABLE: &str = "NOTEBOOK_TEXT_VIEW_REFERENCE";

/// The environment variable that has that text view end at the top of the keyboard rather than fill the scene.
pub const TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE: &str =
    "NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD";

/// The app a program hands its host, opened from the program's arguments and environment.
#[derive(Debug)]
pub struct ProgramApp {
    /// The app.
    pub app: NotebookApp,
    /// When the program started, when its environment asks for the frame log, and `None` otherwise.
    pub frame_log: Option<Instant>,
}

/// Where a program looks for the library it opens when its arguments name none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LibraryPlaces<'a> {
    /// The app's data folder, which holds the library.
    pub data_folder: Option<&'a Path>,
    /// A library file the program brings with it, such as one in an iOS app's bundle, which is copied into the data
    /// folder when no library is there yet ([`place_starter_library`]).
    pub starter_library: Option<&'a Path>,
}

impl ProgramApp {
    /// Opens the library file `arguments` name, which start with the program as [`named_library_file`] takes them,
    /// or else the one in the data folder of `places`, first copying the starter library there when the data folder
    /// holds none. It opens through `storage`, launched at the wall clock's time now with a random seed of its own.
    /// The frame log is asked for when [`FRAME_LOG_VARIABLE`] is set.
    ///
    /// # Errors
    ///
    /// Refuses as [`named_library_file`], [`prepare_library_file`] and [`place_starter_library`] do.
    pub fn open(
        storage: Storage,
        arguments: impl IntoIterator<Item = OsString>,
        places: LibraryPlaces<'_>,
        program_started: Instant,
    ) -> Result<Self, LibraryFileRefused> {
        let launch_time = wall_clock();
        let named = named_library_file(arguments)?;
        let library_file = prepare_library_file(places.data_folder, named.as_deref())?;
        if let (None, Some(starter_library)) = (&named, places.starter_library) {
            place_starter_library(&library_file, starter_library)?;
        }
        Ok(Self {
            app: NotebookApp::new(storage, library_file, launch_time, random_seed()),
            frame_log: std::env::var_os(FRAME_LOG_VARIABLE).map(|_| program_started),
        })
    }

    /// The app, which also writes how far a block drifted in each frame to standard error while the frame log is
    /// asked for.
    #[must_use]
    pub fn logging_drift(self) -> Box<dyn App> {
        if self.frame_log.is_some() {
            Box::new(DriftLog::new(self.app, Box::new(std::io::stderr())))
        } else {
            Box::new(self.app)
        }
    }
}

/// A text input scenario the iOS program's environment asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInputScenario {
    /// What the name of each Darwin notification that drives the scenario starts with, before its verb: the app's
    /// identifier and `.scenario.`.
    pub notification_prefix: String,
    /// The text to show in the platform's own text view in place of the notebook, when one is named.
    pub text_view_reference: Option<String>,
    /// Whether that text view ends at the top of the keyboard, as [`TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE`]
    /// asks.
    pub text_view_reference_above_keyboard: bool,
}

/// The text input scenario the environment asks for: none unless [`SCENARIO_VARIABLE`] is set, with the text of the
/// file [`TEXT_VIEW_REFERENCE_VARIABLE`] names.
///
/// # Errors
///
/// Fails when the file named cannot be read.
pub fn text_input_scenario() -> std::io::Result<Option<TextInputScenario>> {
    if std::env::var_os(SCENARIO_VARIABLE).is_none() {
        return Ok(None);
    }
    let text_view_reference = std::env::var_os(TEXT_VIEW_REFERENCE_VARIABLE)
        .map(std::fs::read_to_string)
        .transpose()?;
    Ok(Some(TextInputScenario {
        notification_prefix: format!("{APP_IDENTIFIER}.scenario."),
        text_view_reference,
        text_view_reference_above_keyboard: std::env::var_os(
            TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD_VARIABLE,
        )
        .is_some(),
    }))
}

/// The wall clock's time now, as a program passes it to the app at launch.
#[must_use]
pub fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}

/// A random seed for the random part of new ids, different in each run of a program.
#[must_use]
pub fn random_seed() -> u64 {
    RandomState::new().hash_one(std::process::id())
}
