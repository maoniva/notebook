//! Puts the parts together and implements the app side of the host contract.
//!
//! [`NotebookApp`] opens a library through the storage thread it is given, lays out the blocks near the viewport,
//! places them in a notebook view and draws the viewport when the host asks for a frame. Scrolling input moves the
//! viewport offset, and the blocks it brings near the viewport are read from storage ahead of the scroll, without
//! the interface thread waiting for them. A
//! primary press puts the caret at the nearest text position, and the caret blinks while the window has focus.
//! Dragging, double and triple clicks and Shift with a press select with the mouse.
//!
//! [`DrawnPlaces`] finds drift between two frames: a block that moved on screen by other than the scroll.
//! [`DriftLog`] runs the app and writes how far a block drifted in each frame, for measuring.
//!
//! [`named_library_file`] finds the library file a program's arguments name, and [`prepare_library_file`] chooses
//! the library file the program opens: the one it names, or the one in the app's own data folder, and never one
//! inside another app's data folder. [`place_starter_library`] copies a starter library that a program brings with it
//! into place when there is no library yet. [`program_words`] refuses a word starting `--` that a program does not
//! take, so that no program takes `--help` for a file. [`ProgramApp`] opens the app from a program's arguments and environment, so that
//! a program holds only its `main`.
//!
//! With part timing's switch on, as in the speed measurement's build or through its own feature `part-timing`, which
//! only `livetree task verify`'s run of its tests turns on, drawing the notebook view inside each stamp is timed as
//! the part `draw_notebook_view_when_due`, and nine values the stamp builds only to compare with the kept one, the
//! toolbar's descriptions and the shell's four, the info sidebar's notes, the note list's look and the clones of the
//! search text and the composition, each as a part named after it, and the shell's steps of typing text over a range,
//! `read_selection_and_find_positions`, `wait_for_storage` and `apply_typed_text` (`docs/architecture.md`, rule 29).

mod block_layouts;
mod caret_placing;
mod drawn_places;
mod drift_log;
mod environment;
mod interface_values;
mod key_store_services;
mod library_file;
mod new_ids;
mod notebook_app;
mod program;
mod program_words;
mod scroll_speed;
mod service_ids;
mod settings;
mod shell;
mod text_units;
mod theme;
mod wakes;

pub use drawn_places::{DrawnPlaces, Drift};
pub use drift_log::{DriftLog, sync_status_name};
pub use key_store_services::{KeyStoreServices, key_store_answer};
pub use library_file::{
    APP_IDENTIFIER, LIBRARY_FILE_NAME, LibraryFileRefused, STARTER_LIBRARY_FILE_NAME,
    named_library_file, place_starter_library, prepare_library_file,
};
pub use notebook_app::{KeptValuesChangedAt, NotebookApp};
pub use program::{
    CONTROL_LOG_VARIABLE, ClockStandsStill, FRAME_LOG_VARIABLE, LAUNCH_TIME_VARIABLE, ProgramApp,
    ProgramPlaces, fixed_launch_time, random_seed, wall_clock,
};
pub use program_words::{UnknownOption, program_words, program_words_or_usage};
pub use shell::DrawnToolbarControl;
