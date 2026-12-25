use host_contract::InputRange;
use notebook_model::{BlockId, NoteId, TextOffset, TextPosition};
use notebook_store::NotePart;

use super::NotebookShell;

/// The note of the selection head's block, kept while the block is loaded so that it can be read back once it is let
/// go of.
#[derive(Clone, Copy, Debug)]
pub struct SelectionHeadNote {
    block: BlockId,
    note: NoteId,
}

impl SelectionHeadNote {
    /// The note of `block`, when it is the block remembered.
    pub fn note_of(self, block: BlockId) -> Option<NoteId> {
        (self.block == block).then_some(self.note)
    }
}

pub(super) fn within_text(position: TextPosition, text: &str) -> TextPosition {
    let mut byte = position.text_offset.get().min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    TextPosition {
        text_offset: TextOffset::new(text, byte).unwrap_or(TextOffset::START),
        ..position
    }
}

impl NotebookShell {
    pub(super) fn remember_selection_head_note(&mut self) {
        let Some(head) = self
            .model
            .text_selection()
            .map(|selection| selection.head.block)
        else {
            return;
        };
        if let Some(note_block) = self.library.loaded_note_block(head) {
            self.selection_head_note = Some(SelectionHeadNote {
                block: head,
                note: note_block.note,
            });
        }
    }

    pub(super) fn note_of_block(&self, block: BlockId) -> Option<NoteId> {
        let loaded = self.library.loaded_note_block(block);
        loaded
            .map(|note_block| note_block.note)
            .or_else(|| self.selection_head_note?.note_of(block))
    }

    pub(super) fn read_selection_back(&mut self) -> bool {
        if self.selection_is_loaded() {
            return true;
        }
        let Some(selection) = self.model.text_selection() else {
            return false;
        };
        let Some(known) = self
            .selection_head_note
            .filter(|known| known.block == selection.head.block)
        else {
            return false;
        };
        self.library.load_note(known.note, NotePart::Whole);
        self.take_in_read_note();
        if !self.selection_is_loaded() {
            return false;
        }
        self.reveal(selection.head);
        self.follow_selection_with_input_text();
        true
    }

    pub(super) fn input_range_after_reading_selection(
        &mut self,
        range: InputRange,
    ) -> Option<InputRange> {
        if self.selection_is_loaded() || range != self.selection_in_input().range() {
            return Some(range);
        }
        if !self.read_selection_back() {
            return None;
        }
        Some(self.selection_in_input().range())
    }

    pub(super) fn selection_is_loaded(&self) -> bool {
        self.model.selection_is_loaded(self.library.loaded_run())
    }
}
