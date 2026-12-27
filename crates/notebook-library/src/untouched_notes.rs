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

    pub fn let_go_of_blocks(&mut self, note: NoteId) {
        self.blocks.retain(|held| held.note != note);
    }

    fn follow_patch(&mut self, patch: &Patch) {
        self.blocks.retain(|held| {
            let block = held.block.id();
            !patch.remove_notes.contains(&held.note)
                && !patch.remove.contains(&block)
                && !patch.put.iter().any(|put| put.block.id() == block)
        });
        let put = (patch.put.iter()).filter(|put| self.notes.contains(&put.note));
        self.blocks.extend(put.cloned());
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
        let made = (patch.put_notes.iter())
            .map(|put_note| put_note.note)
            .filter(|note| !self.removed_notes.iter().any(|removed| removed.id == *note));
        self.untouched_notes.notes.extend(made);
        for written in patch.put.iter().filter(|put| !put.block.is_blank()) {
            if self.untouched_notes.notes.remove(&written.note) {
                let blocks = self.untouched_notes.blocks_of(written.note);
                self.saving.keep_blocks_put(&blocks, time);
                self.untouched_notes.let_go_of_blocks(written.note);
            }
        }
        self.untouched_notes.follow_patch(patch);
        let changed_notes: HashSet<NoteId> = (patch.put.iter().chain(blocks_before))
            .map(|note_block| note_block.note)
            .collect();
        let is_across_notes = changed_notes.len() > 1;
        if is_across_notes {
            let changed_untouched = changed_notes.intersection(&self.untouched_notes.notes);
            (self.untouched_notes.changed_with_another).extend(changed_untouched);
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
