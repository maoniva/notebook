use notebook_model::NoteId;
use notebook_store::{DeletedNote, NoteSummary};

use crate::open_library::OpenLibrary;

impl OpenLibrary {
    /// Where `note` is among the open notebook's notes, or `None` when it is not one of them.
    #[must_use]
    pub fn place_of_note(&self, note: NoteId) -> Option<usize> {
        let notes = &self.notebook()?.notes;
        notes.iter().position(|summary| summary.id == note)
    }

    /// The summary of `note`, or `None` when it is not one of the open notebook's notes.
    #[must_use]
    pub fn note_summary(&self, note: NoteId) -> Option<&NoteSummary> {
        let notes = &self.notebook()?.notes;
        notes.iter().find(|summary| summary.id == note)
    }

    /// The note after `note` in the open notebook, or the one before it when it is the last.
    #[must_use]
    pub fn neighbour_of_note(&self, note: NoteId) -> Option<NoteId> {
        let place = self.place_of_note(note)?;
        let notes = &self.notebook()?.notes;
        let neighbour = notes
            .get(place + 1)
            .or_else(|| notes.get(place.checked_sub(1)?));
        neighbour.map(|summary| summary.id)
    }

    /// `note` as [`Self::deleted_notes`] holds it, or `None` when it is not one of them.
    #[must_use]
    pub fn deleted_note(&self, note: NoteId) -> Option<&DeletedNote> {
        (self.deleted_notes().iter()).find(|deleted| deleted.summary.id == note)
    }
}
