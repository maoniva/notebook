use std::collections::HashSet;

use notebook_model::BlockId;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn let_go_of_layouts_not_loaded(&mut self) {
        let loaded: HashSet<BlockId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        self.layouts.retain(|block, _| loaded.contains(block));
    }
}
