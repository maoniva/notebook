use host_contract::InputRange;
use notebook_model::{BlockId, NoteId};
use notebook_store::NotePart;

use super::NotebookApp;

/// The note of the selection head's block, kept while the block is loaded so that it can be read back once it is let
/// go of.
#[derive(Clone, Copy, Debug)]
pub struct SelectionHeadNote {
    block: BlockId,
    note: NoteId,
}

impl NotebookApp {
    pub(super) fn remember_selection_head_note(&mut self) {
        let Some(head) = self.selection.map(|selection| selection.head.block) else {
            return;
        };
        if let Some(note_block) = self.library.loaded_note_block(head) {
            self.selection_head_note = Some(SelectionHeadNote {
                block: head,
                note: note_block.note,
            });
        }
    }

    /// Reads back the note of the selection when its blocks were let go of, and moves the viewport to show the
    /// selection head. Says whether the selection is loaded. It does not tell the platform, since the platform may
    /// be asking through the text input document.
    pub(super) fn read_selection_back(&mut self) -> bool {
        if self.selection_is_loaded() {
            return true;
        }
        let Some(selection) = self.selection else {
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

    /// The range the platform names as the selection, once the selection is read back, when the platform names the
    /// selection the app gave it while the selection was not in the input text. `None` when it cannot be read back.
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
        self.selection.is_none_or(|selection| {
            [selection.anchor.block, selection.head.block]
                .into_iter()
                .all(|block| self.library.loaded_note_block(block).is_some())
        })
    }
}
