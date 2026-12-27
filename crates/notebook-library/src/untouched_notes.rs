use std::collections::HashSet;

use notebook_editing::Patch;
use notebook_model::{NoteBlock, NoteId};

use crate::OpenLibrary;

impl OpenLibrary {
    /// Whether `note` is a blank note made since the library was opened that never held anything but whitespace. A
    /// note that text was typed in is not, even once it was deleted or undone, nor is a blank note read from the
    /// library file. Nor is one that an edit changed together with another note, since the undo step of that edit would
    /// go with the note, and with it what it holds of the other note.
    #[must_use]
    pub fn note_is_untouched(&self, note: NoteId) -> bool {
        self.untouched_notes.contains(&note)
    }

    pub(crate) fn follow_untouched_notes(&mut self, patch: &Patch, before: &[NoteBlock]) {
        let made = (patch.put_notes.iter())
            .map(|put_note| put_note.note)
            .filter(|note| !self.removed_notes.iter().any(|removed| removed.id == *note));
        self.untouched_notes.extend(made);
        self.follow_text_put(&patch.put);
        let changed: HashSet<NoteId> = (patch.put.iter().chain(before))
            .map(|note_block| note_block.note)
            .collect();
        if changed.len() > 1 {
            self.untouched_notes.retain(|note| !changed.contains(note));
        }
    }

    pub(crate) fn follow_text_put<'a>(&mut self, put: impl IntoIterator<Item = &'a NoteBlock>) {
        for written in put.into_iter().filter(|put| !put.block.is_blank()) {
            self.untouched_notes.remove(&written.note);
        }
    }
}
