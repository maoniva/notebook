use notebook_model::{BlockId, NotebookId};
use notebook_store::Save;

use crate::script::steps::BlockName;

/// The blocks of a script's library by their names: the number of their note in the notebook and their number in
/// the note, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryNames {
    notebook: Option<NotebookId>,
    notes: Vec<Vec<BlockId>>,
}

impl LibraryNames {
    /// The names of the blocks `save` writes, with its notes in the order they were created and the blocks of each
    /// in the order of their order keys.
    pub fn of(save: &Save) -> Self {
        let mut notes: Vec<_> = save.notes.iter().collect();
        notes.sort_by_key(|note| (note.created, note.id));
        let blocks_of_note = |note| {
            let mut blocks: Vec<_> = save
                .blocks
                .iter()
                .filter(|note_block| note_block.note == note)
                .map(|note_block| &note_block.block)
                .collect();
            blocks.sort_by(|one, other| one.order_key().cmp(other.order_key()));
            blocks.iter().map(|block| block.id()).collect()
        };
        Self {
            notebook: save.notebooks.first().map(|notebook| notebook.id),
            notes: notes.iter().map(|note| blocks_of_note(note.id)).collect(),
        }
    }

    pub const fn notebook(&self) -> Option<NotebookId> {
        self.notebook
    }

    pub fn block(&self, name: BlockName) -> Result<BlockId, String> {
        name.note
            .checked_sub(1)
            .and_then(|note| self.notes.get(note))
            .and_then(|blocks| blocks.get(name.block.checked_sub(1)?))
            .copied()
            .ok_or_else(|| format!("the library has no {name}"))
    }

    /// The blocks from `first` through `last`, in notebook order.
    pub fn blocks_from(&self, first: BlockName, last: BlockName) -> Result<Vec<BlockId>, String> {
        let (first_block, last_block) = (self.block(first)?, self.block(last)?);
        let in_order: Vec<BlockId> = self.notes.iter().flatten().copied().collect();
        let place = |block| in_order.iter().position(|named| *named == block);
        match (place(first_block), place(last_block)) {
            (Some(start), Some(end)) if start <= end => Ok(in_order[start..=end].to_vec()),
            _ => Err(format!("{first} does not come before {last}")),
        }
    }

    pub fn name_of(&self, block: BlockId) -> Option<BlockName> {
        self.notes.iter().enumerate().find_map(|(note, blocks)| {
            let index = blocks.iter().position(|named| *named == block)?;
            Some(BlockName {
                note: note + 1,
                block: index + 1,
            })
        })
    }
}
