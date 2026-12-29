//! The open library in memory: the loaded blocks, the reads that load more, and the one place a patch is applied to
//! them.
//!
//! [`OpenLibrary`] holds one run of loaded blocks, next to each other in notebook order, and asks the storage thread
//! for more at either end, or for blocks of a note or around a place far away to load in their place. It sends requests
//! without waiting, and waits for their replies only when its caller asks it to. [`OpenLibrary::apply`] applies a
//! planned patch to the loaded blocks, through [`notebook_editing::apply_patch`], and to the notes' summaries, the one
//! place a patch changes the open library (ADR 0003). It marks the blocks and notes it changes unsaved, but for those
//! of an untouched note ([`OpenLibrary::note_is_untouched`]), which it keeps in memory alone until text is put in the
//! note. [`OpenLibrary::save`] saves what is unsaved, with the exact note heights and the viewport anchor, and
//! [`OpenLibrary::save_due`] says when it is next due.
//!
//! [`OpenLibrary::apply_edit`] also records each edit as an undo step, and [`OpenLibrary::undo`] and
//! [`OpenLibrary::redo`] apply a step's patches as ordinary patches, once [`OpenLibrary::read_to_undo`] or
//! [`OpenLibrary::read_to_redo`] has read the blocks they change.
//!
//! [`prepare_library_file`] chooses the library file a program opens, and never one inside another app's data folder.
//! [`place_starter_library`] copies a starter library into place when there is no library yet.

mod awaited_answers;
mod blocks_not_stored;
mod deleted_notes;
mod finding_notes;
mod first_notebook;
mod ignoring_words;
mod last_in_use;
mod library_error;
mod library_file_to_open;
mod loaded_blocks;
mod loading_in_place;
mod note_copies;
mod note_order;
mod notebook_changes;
mod open_library;
mod patches;
mod remote_changes;
mod saving;
mod search;
mod settings_holding;
mod sidebars;
mod summaries;
mod switching;
mod taking_in;
mod undoing;
mod untouched_notes;
mod window_place;

pub use library_error::LibraryError;
pub use library_file_to_open::{
    APP_IDENTIFIER, LIBRARY_FILE_NAME, LibraryFileRefused, STARTER_LIBRARY_FILE_NAME,
    place_starter_library, prepare_library_file,
};
pub use note_copies::NoteCopy;
pub use open_library::{OpenLibrary, OpenNotebook};
pub use remote_changes::RemoteChangeTaken;
pub use saving::{SAVE_DELAY, SAVE_RETRY_DELAY, ViewToSave};
pub use search::SearchAnswer;
