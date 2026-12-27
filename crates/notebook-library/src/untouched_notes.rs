use std::collections::HashSet;

use notebook_editing::Patch;
use notebook_model::{NoteBlock, NoteId};

use crate::OpenLibrary;

impl OpenLibrary {
    /// Whether `note` is a blank note made since the library was opened that never held anything but whitespace. A
    /// note that text was typed in is not, even once it was deleted or undone, nor is a blank note read from the
    /// library file.
    #[must_use]
    pub fn note_is_untouched(&self, note: NoteId) -> bool {
        self.untouched_notes.contains(&note)
    }

    /// Whether `note` goes when the person leaves it: it is untouched, and no edit changed it together with another
    /// note, whose undo step would go with it, and with that step what it holds of the other note.
    #[must_use]
    pub fn note_goes_when_left(&self, note: NoteId) -> bool {
        self.note_is_untouched(note) && !self.notes_changed_with_another.contains(&note)
    }

    pub(crate) fn follow_untouched_notes(&mut self, patch: &Patch, blocks_before: &[NoteBlock]) {
        let made = (patch.put_notes.iter())
            .map(|put_note| put_note.note)
            .filter(|note| !self.removed_notes.iter().any(|removed| removed.id == *note));
        self.untouched_notes.extend(made);
        self.follow_text_put(&patch.put);
        let changed_notes: HashSet<NoteId> = (patch.put.iter().chain(blocks_before))
            .map(|note_block| note_block.note)
            .collect();
        let is_across_notes = changed_notes.len() > 1;
        if is_across_notes {
            self.notes_changed_with_another
                .extend(changed_notes.intersection(&self.untouched_notes));
        }
    }

    pub(crate) fn follow_text_put<'a>(&mut self, put: impl IntoIterator<Item = &'a NoteBlock>) {
        for written in put.into_iter().filter(|put| !put.block.is_blank()) {
            self.untouched_notes.remove(&written.note);
        }
    }
}
