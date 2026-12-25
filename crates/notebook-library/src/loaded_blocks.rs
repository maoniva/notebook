use std::ops::{Deref, DerefMut};

use notebook_model::{ListPlace, NoteId, list_places};
use notebook_store::NoteBlock;

use crate::OpenLibrary;

#[derive(Debug, Default)]
pub struct LoadedBlocks {
    blocks: Vec<NoteBlock>,
    revision: u64,
}

impl LoadedBlocks {
    pub const fn revision(&self) -> u64 {
        self.revision
    }
}

impl Deref for LoadedBlocks {
    type Target = Vec<NoteBlock>;

    fn deref(&self) -> &Self::Target {
        &self.blocks
    }
}

impl DerefMut for LoadedBlocks {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.revision += 1;
        &mut self.blocks
    }
}

impl OpenLibrary {
    /// The place of each loaded block in its list, which goes no further than the blocks loaded.
    #[must_use]
    pub fn loaded_list_places(&self) -> Vec<ListPlace> {
        list_places(
            &self.loaded_blocks,
            self.list_numbering_before_loaded.clone(),
            !self.reaches_start() && !self.first_loaded_note_is_whole(),
        )
    }

    fn first_loaded_note_is_whole(&self) -> bool {
        self.loaded_blocks
            .first()
            .is_some_and(|first| self.note_is_loaded_whole(first.note))
    }

    pub(crate) fn note_is_loaded_whole(&self, note: NoteId) -> bool {
        let loaded_of_note = self
            .loaded_blocks
            .iter()
            .filter(|note_block| note_block.note == note)
            .count();
        self.notebook()
            .and_then(|notebook| notebook.notes.iter().find(|summary| summary.id == note))
            .is_some_and(|summary| {
                u64::try_from(loaded_of_note).is_ok_and(|loaded| loaded == summary.block_count)
            })
    }

    /// The loaded blocks, next to each other in notebook order.
    #[must_use]
    pub fn loaded_blocks(&self) -> &[NoteBlock] {
        &self.loaded_blocks
    }

    /// A number that changes each time the loaded blocks do, and with them whether they reach either end of the
    /// notebook and the list numbering before them.
    #[must_use]
    pub const fn loaded_blocks_revision(&self) -> u64 {
        self.loaded_blocks.revision()
    }
}
