//! Generated libraries, the programs that make one, place its viewport anchor and time reading and saving it, the
//! program that reads what a library file holds of sync, and the script runner.
//!
//! A generated library is made from a [`Recipe`]: [`Recipe::content`] gives everything it holds as one storage
//! save, and [`make_generated_library`] writes that into a library file. The same recipe always gives the same file.
//! The `generate-library` program does the same from the command line, through [`generate_library`], and
//! [`time_reads`], [`time_saves`], [`time_slice_writes`] and [`time_saving_while_pulling`] are what the
//! `measure-reading`, `measure-saving`, `measure-slice-writing` and `measure-saving-while-pulling` programs run.
//!
//! A script is a text file of input and expectations run against `notebook-app` on the test host, in the format
//! `docs/design/scripts.md` gives. [`run_script_file`] runs one, and its failure names the file, the line and what
//! differed. The crate's test program runs every script in its `scripts` folder. [`run_script_file_on`] runs one on
//! another [`ScriptHost`], such as a real host's window that the `notebook-script-driver` program drives. On the test
//! host the runner draws each frame twice, straight through and from kept layers, and fails when the two differ, but in
//! a script that counts instructions and in the generated runs (`docs/design/scripts.md`, "The layer checks").
//! [`sync_harness`] runs several devices' sync engines, as a script's `devices` line does.
//!
//! The `read-sync-library` program, through [`report_sync_library`], prints whether a library file joined a library
//! and how many records it agreed on, reading the file only, for the tools that check a device synced.
//!
//! # What a test can take from here
//!
//! - Several devices syncing: a script's `devices` line, or in Rust [`sync_harness`]: a [`sync_harness::HarnessServer`]
//!   the devices share, a [`sync_harness::DeviceEngine`] for each with its own library file and key, stepped round by
//!   round on the test's thread, and [`sync_harness::sync_library_file`] and [`sync_harness::open_library_file`] for
//!   one file. [`LibraryRows`] reads what a library file holds, to compare devices.
//! - A library to start from: [`notes_of_lines`] for a storage save of notes from their texts, [`make_library_file`]
//!   to write a save into a library file, and [`Recipe`] with [`make_generated_library`] for a large generated one.
//!   A script's `library file` line opens a copy of a saved file of an earlier version, from the tests of
//!   `notebook-store-sqlite`.
//! - Storage for an app under test: [`start_storage_that_answers_at_once`].
//! - A remote change with no sync engine behind it: [`NoReceipt`] as its receipt.
//! - A folder for a test's files: [`ScratchFolder`], under [`worktree_scratch_folder`].
//! - A script run from Rust: [`run_script`] and [`assert_script_file_passes`]; what a frame drew: [`drawn_items`].
//! - An app's frames checked for their layer groups as a script's are, whatever the app: [`LayerChecks`].

mod animation_times;
mod content;
mod drawn_items;
mod generate_command;
mod generated_library;
mod generated_runs_command;
mod layer_checks;
mod layer_scenarios;
mod layout_settings_times;
mod library_rows;
mod no_receipt;
mod note_list_times;
mod notebook_switching_times;
mod pulling_times;
mod random;
mod reading_times;
mod recipe;
mod saving_times;
mod scratch_folder;
mod script;
mod search_times;
mod sidebar_times;
mod slice_writing_times;
/// The multi-device harness, which steps several devices' sync engines with no thread.
///
/// The devices share one in-memory server, each with its own library file and key, and a test decides when each
/// round runs and where a device crashes.
pub mod sync_harness;
mod sync_library_report;
mod text;
mod timing_host;
mod unchanged_frame_times;
mod watched_app;

pub use animation_times::time_animation;
pub use content::notes_of_lines;
pub use drawn_items::{
    DrawnFont, DrawnItem, DrawnShape, DrawnText, drawn_items, frames_show_the_same,
};
pub use generate_command::generate_library;
pub use generated_library::{
    GeneratedLibraryError, make_generated_library, make_library_file, refuse_protected_data_folder,
};
pub use generated_runs_command::run_generated_runs;
pub use layer_checks::LayerChecks;
pub use layer_scenarios::{
    LAYER_SCENARIO_STARTED, LAYER_SCENARIO_STOPPED, LayerScenario, LayerScenarioRenderer,
    LayerScenarioRun, TurningShape, run_layer_scenario,
};
pub use layout_settings_times::time_layout_settings;
pub use library_rows::LibraryRows;
pub use no_receipt::NoReceipt;
pub use note_list_times::time_note_list;
pub use notebook_switching_times::time_notebook_switching;
pub use pulling_times::time_saving_while_pulling;
pub use reading_times::time_reads;
pub use recipe::{LongNote, OtherNotebook, Recipe};
pub use saving_times::time_saves;
pub use scratch_folder::{ScratchFolder, worktree_scratch_folder};
pub use script::{
    AnswersKeyStore, ButtonGoing, DrivenPlace, GeneratedRun, GeneratedRunFailure, GeneratedUndoRun,
    GeneratedUndoRunFailure, InputMethodInput, LaidSlots, MouseLeaveOrCancel, MousePhase,
    OpenScriptHost, PassedOver, RunWithEveryLayerOff, ScriptFailure, ScriptHost,
    assert_script_file_passes, driven_place_of_script_file, run_script, run_script_file,
    run_script_file_on, run_script_on, run_script_with_every_layer_off,
    run_script_with_stored_image_update, save_note_order, save_viewport_anchor, shortest_failing,
    start_storage_that_answers_at_once,
};
pub use search_times::{SEARCHES, time_search};
pub use sidebar_times::time_sidebars;
pub use slice_writing_times::{report_slice_writes, time_slice_writes};
pub use stored_images::{DrawnOn, StoredImageUpdate};
pub use sync_library_report::report_sync_library;
pub use unchanged_frame_times::{
    app_at_rest_with_both_sidebars, time_unchanged_frames, time_unchanged_frames_on,
};
pub use watched_app::{
    FrameWatch, LastFrameKept, WatchedApp, WatchedNotebook, why_a_driven_window_does_not_run,
};
