use notebook_model::NoteId;
use notebook_store::{DeletedNote, NoteSummary};

use crate::open_library::OpenLibrary;

impl OpenLibrary {
    /// Where `note` is among the open notebook's notes, with its summary, or `None` when it is not one of them.
    #[must_use]
    pub fn note_with_its_place(&self, note: NoteId) -> Option<(usize, &NoteSummary)> {
        let mut notes = self.notebook()?.notes.iter().enumerate();
        notes.find(|(_, summary)| summary.id == note)
    }

    /// Where `note` is among the open notebook's notes, or `None` when it is not one of them.
    #[must_use]
    pub fn place_of_note(&self, note: NoteId) -> Option<usize> {
        self.note_with_its_place(note).map(|(place, _)| place)
    }

    /// The summary of `note`, or `None` when it is not one of the open notebook's notes.
    #[must_use]
    pub fn note_summary(&self, note: NoteId) -> Option<&NoteSummary> {
        self.note_with_its_place(note).map(|(_, summary)| summary)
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
