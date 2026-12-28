use std::collections::HashSet;

use notebook_editing::Patch;
use notebook_model::{BlockId, NoteBlock, NoteId, Time};
use notebook_store::Direction;

use crate::OpenLibrary;
use crate::saving::ViewToSave;

/// The untouched notes of the open notebook. No save holds one and storage knows none, so their blocks are kept here
/// and put among the blocks each read gives.
#[derive(Debug, Default)]
pub struct UntouchedNotes {
    notes: HashSet<NoteId>,
    changed_with_another: HashSet<NoteId>,
    blocks: Vec<NoteBlock>,
}

impl UntouchedNotes {
    pub fn holds(&self, note: NoteId) -> bool {
        self.notes.contains(&note)
    }

    pub fn note_of(&self, block: BlockId) -> Option<NoteId> {
        let held = (self.blocks.iter()).find(|held| held.block.id() == block)?;
        Some(held.note)
    }

    pub fn blocks(&self) -> &[NoteBlock] {
        &self.blocks
    }

    pub fn blocks_of(&self, note: NoteId) -> Vec<NoteBlock> {
        let mut blocks: Vec<NoteBlock> = (self.blocks.iter())
            .filter(|held| held.note == note)
            .cloned()
            .collect();
        blocks.sort_by(|a, b| a.block.order_key().cmp(b.block.order_key()));
        blocks
    }

    /// Forgets `note` and all that is kept of it, and says whether it was untouched.
    pub fn let_go_of(&mut self, note: NoteId) -> bool {
        self.changed_with_another.remove(&note);
        self.blocks.retain(|held| held.note != note);
        self.notes.remove(&note)
    }

    fn follow_patch(
        &mut self,
        patch: &Patch,
        made: impl Iterator<Item = NoteId>,
        blocks_before: &[NoteBlock],
    ) -> Vec<NoteBlock> {
        self.notes.extend(made);
        let touched_blocks = self.take_blocks_of_notes_given_text(patch);
        self.change_blocks(patch);
        self.mark_changed_with_another(patch, blocks_before);
        touched_blocks
    }

    fn take_blocks_of_notes_given_text(&mut self, patch: &Patch) -> Vec<NoteBlock> {
        let mut taken = Vec::new();
        for written in patch.put.iter().filter(|put| !put.block.is_blank()) {
            if self.holds(written.note) {
                taken.extend(self.blocks_of(written.note));
                self.let_go_of(written.note);
            }
        }
        taken
    }

    fn change_blocks(&mut self, patch: &Patch) {
        self.blocks.retain(|held| {
            let block = held.block.id();
            !patch.remove_notes.contains(&held.note)
                && !patch.remove.contains(&block)
                && !patch.put.iter().any(|put| put.block.id() == block)
        });
        let put = (patch.put.iter()).filter(|put| self.notes.contains(&put.note));
        self.blocks.extend(put.cloned());
    }

    fn mark_changed_with_another(&mut self, patch: &Patch, blocks_before: &[NoteBlock]) {
        let changed_notes: HashSet<NoteId> = (patch.put.iter().chain(blocks_before))
            .map(|note_block| note_block.note)
            .collect();
        if changed_notes.len() > 1 {
            let changed_untouched = changed_notes.intersection(&self.notes);
            self.changed_with_another.extend(changed_untouched);
        }
    }
}

impl OpenLibrary {
    /// Whether `note` is a blank note made since the library was opened that never held anything but whitespace. A
    /// note that text was typed in is not, even once it was deleted or undone, nor is a blank note read from the
    /// library file. No save holds an untouched note.
    #[must_use]
    pub fn note_is_untouched(&self, note: NoteId) -> bool {
        self.untouched_notes.holds(note)
    }

    /// Whether `note` goes when the person leaves it: it is untouched, and no edit changed it together with another
    /// note, whose undo step would go with it, and with that step what it holds of the other note.
    #[must_use]
    pub fn note_goes_when_left(&self, note: NoteId) -> bool {
        self.note_is_untouched(note) && !self.untouched_notes.changed_with_another.contains(&note)
    }

    pub(crate) fn follow_untouched_notes(
        &mut self,
        patch: &Patch,
        blocks_before: &[NoteBlock],
        time: Time,
    ) {
        let removed_notes = &self.removed_notes;
        let made = (patch.put_notes.iter())
            .map(|put_note| put_note.note)
            .filter(|note| !removed_notes.iter().any(|removed| removed.id == *note));
        let touched_blocks = (self.untouched_notes).follow_patch(patch, made, blocks_before);
        if !touched_blocks.is_empty() {
            self.saving.keep_blocks_put(&touched_blocks, time);
            self.date_notes_begun(&touched_blocks, time);
        }
    }

    fn date_notes_begun(&mut self, blocks: &[NoteBlock], time: Time) {
        let notes = self.notebook.iter_mut().flat_map(|open| &mut open.notes);
        for begun in notes.filter(|note| blocks.iter().any(|block| block.note == note.id)) {
            begun.created = begun.created.max(time);
        }
    }

    pub(crate) fn without_untouched_notes(&self, view: ViewToSave) -> ViewToSave {
        ViewToSave {
            note_heights: (view.note_heights.into_iter())
                .filter(|height| !self.note_is_untouched(height.note))
                .collect(),
            viewport_anchor: (view.viewport_anchor)
                .filter(|anchor| self.untouched_notes.note_of(anchor.block).is_none()),
            ..view
        }
    }

    pub(crate) fn saved_note_beside(&self, note: NoteId, direction: Direction) -> Option<NoteId> {
        let notes = &self.notebook.as_ref()?.notes;
        let place = notes.iter().position(|summary| summary.id == note)?;
        let is_saved = |note: &NoteId| !self.note_is_untouched(*note);
        match direction {
            Direction::Forward => {
                (notes[place + 1..].iter().map(|summary| summary.id)).find(is_saved)
            }
            Direction::Backward => {
                (notes[..place].iter().rev().map(|summary| summary.id)).find(is_saved)
            }
        }
    }
}
