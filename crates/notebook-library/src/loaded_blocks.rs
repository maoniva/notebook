use std::ops::{Deref, DerefMut};

use notebook_store::NoteBlock;

/// The loaded blocks, with a revision that each change of them raises.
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
