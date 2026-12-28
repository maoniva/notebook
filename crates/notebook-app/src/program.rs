use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use host_contract::{App, EmojiFont, SystemFontFiles};
use notebook_model::Time;
use notebook_store::Storage;
use notebook_sync_contract::{SyncEngine, ToEngine};

use crate::{
    DriftLog, KeyStoreServices, LibraryFileRefused, NotebookApp, named_library_file,
    place_starter_library, prepare_library_file,
};

/// The environment variable that asks a program for its frame log: a line on standard error for each step of opening
/// and for each frame presented, with the times, for measuring.
pub const FRAME_LOG_VARIABLE: &str = "NOTEBOOK_FRAME_LOG";

/// The environment variable that asks a program to write its controls' places on the frame log too.
///
/// See [`DriftLog::logging_controls`]: a run of the real program can then find a control by its role and label.
pub const CONTROL_LOG_VARIABLE: &str = "NOTEBOOK_CONTROL_LOG";

/// The environment variable that fixes the app's clock.
///
/// It holds milliseconds since the Unix epoch, in place of the wall clock's time, and the clock stands still at it
/// ([`NotebookApp::with_clock_standing_still`]), so that what a run shows from the clock, such as a note list row's
/// time, is the same in every run, however long it takes. A program with it syncs nothing
/// ([`ProgramApp::syncing_through`]).
pub const LAUNCH_TIME_VARIABLE: &str = "NOTEBOOK_LAUNCH_TIME";

/// Why a program whose clock stands still at [`LAUNCH_TIME_VARIABLE`] syncs nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockStandsStill;

impl std::fmt::Display for ClockStandsStill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "sync is off: the clock stands still at {LAUNCH_TIME_VARIABLE}, so new ids are numbered 1, 2, 3 as on \
             any other device whose clock stands still, and would clash"
        )
    }
}

impl std::error::Error for ClockStandsStill {}

/// The app a program hands its host, opened from the program's arguments and environment.
#[derive(Debug)]
pub struct ProgramApp {
    /// The app.
    pub app: NotebookApp,
    /// When the program started, when its environment asks for the frame log, and `None` otherwise.
    pub frame_log: Option<Instant>,
}

/// Where a program finds what it opens: the library, when its arguments name none, and the platform's fonts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgramPlaces<'a> {
    /// The app's data folder, which holds the library.
    pub data_folder: Option<&'a Path>,
    /// A library file the program brings with it, such as one in an iOS app's bundle, which is copied into the data
    /// folder when no library is there yet ([`place_starter_library`]).
    pub starter_library: Option<&'a Path>,
    /// The platform's colour emoji font, which its host names ([`NotebookApp::with_emoji_font`]), or `None` when
    /// the platform has none.
    pub emoji_font: Option<&'a EmojiFont>,
    /// The files of the platform's own font, which its host names ([`NotebookApp::with_system_font_files`]), or
    /// `None` when it names none.
    pub system_font_files: Option<&'a SystemFontFiles>,
}

impl ProgramApp {
    /// Opens the library file `arguments` name, which start with the program as [`named_library_file`] takes them,
    /// or else the one in the data folder of `places`, first copying the starter library there when the data folder
    /// holds none. It opens through `storage`, launched at the wall clock's time now with a random seed of its own,
    /// or with its clock standing still at the time [`LAUNCH_TIME_VARIABLE`] gives,
    /// and draws emoji in the emoji font of `places`, and text in the system's font from the files of `places`.
    /// The frame log is asked for when [`FRAME_LOG_VARIABLE`] is set.
    ///
    /// # Errors
    ///
    /// Refuses as [`named_library_file`], [`prepare_library_file`] and [`place_starter_library`] do.
    pub fn open(
        storage: Storage,
        arguments: impl IntoIterator<Item = OsString>,
        places: ProgramPlaces<'_>,
        program_started: Instant,
    ) -> Result<Self, LibraryFileRefused> {
        let fixed_launch_time =
            fixed_launch_time(std::env::var_os(LAUNCH_TIME_VARIABLE).as_deref());
        let launch_time = fixed_launch_time.unwrap_or_else(wall_clock);
        let named = named_library_file(arguments)?;
        let library_file = prepare_library_file(places.data_folder, named.as_deref())?;
        if let (None, Some(starter_library)) = (&named, places.starter_library) {
            place_starter_library(&library_file, starter_library)?;
        }
        let app = NotebookApp::new(storage, library_file, launch_time, random_seed());
        let app = if fixed_launch_time.is_some() {
            app.with_clock_standing_still()
        } else {
            app.with_wall_clock(|_| wall_clock())
        };
        let app = match places.emoji_font {
            Some(emoji_font) => app.with_emoji_font(emoji_font),
            None => app,
        };
        Ok(Self {
            app: match places.system_font_files {
                Some(files) => app.with_system_font_files(files),
                None => app,
            },
            frame_log: std::env::var_os(FRAME_LOG_VARIABLE).map(|_| program_started),
        })
    }

    /// The app, syncing through `sync_engine` when the program made one ([`NotebookApp::with_sync_engine`]), with
    /// the host's key stores named by `key_store_services` ([`NotebookApp::with_key_store_services`]).
    ///
    /// An app whose clock stands still syncs nothing: it numbers its new ids 1, 2, 3, as every such app does, so
    /// they would clash with another device's. The engine is then closed, and the refusal says why.
    #[must_use]
    pub fn syncing_through(
        self,
        sync_engine: Option<SyncEngine>,
        key_store_services: KeyStoreServices,
    ) -> (Self, Option<ClockStandsStill>) {
        let app = self.app.with_key_store_services(key_store_services);
        let (app, refused) = match sync_engine {
            Some(engine) if app.clock_stands_still() => {
                let _closed_or_ended = engine.send(ToEngine::Close);
                (app, Some(ClockStandsStill))
            }
            Some(engine) => (app.with_sync_engine(engine), None),
            None => (app, None),
        };
        (Self { app, ..self }, refused)
    }

    /// The app, which also writes how far a block drifted in each frame to standard error while the frame log is
    /// asked for, and its controls' places when [`CONTROL_LOG_VARIABLE`] is set too.
    #[must_use]
    pub fn logging_drift(self) -> Box<dyn App> {
        if self.frame_log.is_some() {
            let log = DriftLog::new(self.app, Box::new(std::io::stderr()));
            if std::env::var_os(CONTROL_LOG_VARIABLE).is_some() {
                Box::new(log.logging_controls())
            } else {
                Box::new(log)
            }
        } else {
            Box::new(self.app)
        }
    }
}

/// The wall clock's time now, as a program passes it to the app at launch.
#[must_use]
pub fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}

/// The time a program launches at with its clock standing still, as [`LAUNCH_TIME_VARIABLE`] holds it.
///
/// It is the time `fixed` gives in milliseconds since the Unix epoch, or `None` when it gives none or none that reads
/// as a number, and the program launches at the wall clock's now.
#[must_use]
pub fn fixed_launch_time(fixed: Option<&std::ffi::OsStr>) -> Option<Time> {
    fixed
        .and_then(std::ffi::OsStr::to_str)
        .and_then(|millis| millis.trim().parse::<i64>().ok())
        .map(Time::from_unix_millis)
}

/// A random seed for the random part of new ids, different in each run of a program.
#[must_use]
pub fn random_seed() -> u64 {
    RandomState::new().hash_one(std::process::id())
}
