use notebook_model::{BlockId, TextSelection};
use notebook_store::NoteBlock;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn blocks_touched_by(&self, selection: TextSelection) -> Vec<NoteBlock> {
        let loaded = self.library.loaded_blocks();
        let place = |block: BlockId| self.library.place_of(block);
        match (place(selection.anchor.block), place(selection.head.block)) {
            (Some(anchor), Some(head)) => loaded[anchor.min(head)..=anchor.max(head)].to_vec(),
            _ => Vec::new(),
        }
    }
}
