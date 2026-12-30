use interface_kit::{ControlId, DialogAnswer};
use notebook_model::{NoteId, NotebookId};

use crate::dialog_buttons::CONFIRM;

/// The id the note dialogs are described with.
pub const NOTE_DIALOG: ControlId = ControlId::new("note dialog", 0);

/// What a note dialog asks before it is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteDialogAsks {
    /// Whether to move a note that holds text to Recently Deleted, named by its note preview.
    Delete {
        /// The note.
        note: NoteId,
        /// Its note preview, `None` for a blank note.
        preview: Option<String>,
    },
    /// Whether to delete a note in Recently Deleted for good, named by its note preview.
    DeletePermanently {
        /// The note.
        note: NoteId,
        /// Its note preview, `None` for a blank note.
        preview: Option<String>,
    },
    /// Whether to delete every note in a notebook's Recently Deleted for good.
    DeleteAll {
        /// The notebook.
        notebook: NotebookId,
    },
}

impl NoteDialogAsks {
    /// What to do once a note dialog that asks this is answered with `answer`: what it asks, or `None` when it was
    /// cancelled.
    #[must_use]
    pub fn confirmed_by(self, answer: &DialogAnswer) -> Option<Self> {
        (answer.button == CONFIRM).then_some(self)
    }
}
