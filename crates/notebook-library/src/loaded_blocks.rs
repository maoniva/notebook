use std::ops::{Deref, DerefMut};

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
    /// The number of each loaded block in its list, or `None` for a block that is not a numbered item.
    #[must_use]
    pub fn loaded_list_numbers(&self) -> Vec<Option<u32>> {
        self.list_numbering_before_loaded
            .clone()
            .numbers_of(&self.loaded_blocks)
            .collect()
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
