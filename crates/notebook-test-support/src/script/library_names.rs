use notebook_editing::LoadedRun;
use notebook_model::{BlockId, NoteId, NotebookId};
use notebook_store::Save;

use crate::script::steps::BlockName;

/// The blocks of a script's library by their names: the number of their note in the notebook and their number in
/// the note, from 1.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryNames {
    notebooks_at_launch: Vec<(String, NotebookId)>,
    notes: Vec<(NoteId, Vec<BlockId>)>,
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
            notebooks_at_launch: save
                .notebooks
                .iter()
                .map(|notebook| (notebook.name.clone(), notebook.id))
                .collect(),
            notes: notes
                .iter()
                .map(|note| (note.id, blocks_of_note(note.id)))
                .collect(),
        }
    }

    /// Names the notes as `notes` now are, in notebook order, so a note an edit removed has no name and the notes
    /// after it take the numbers before, and names the blocks of every note that `run` holds whole as they are now,
    /// so a block an edit made has a name and a block it removed has none.
    pub fn follow(&mut self, notes: &[NoteId], run: LoadedRun<'_>) {
        if notes.is_empty() {
            return self.follow_blocks(run);
        }
        let mut named = std::mem::take(&mut self.notes);
        self.notes = notes
            .iter()
            .map(|note| {
                let blocks = named
                    .iter()
                    .position(|(id, _)| id == note)
                    .map_or_else(Vec::new, |place| named.swap_remove(place).1);
                (*note, blocks)
            })
            .collect();
        self.follow_blocks(run);
    }

    fn follow_blocks(&mut self, run: LoadedRun<'_>) {
        let blocks = run.blocks;
        let mut start = 0;
        while start < blocks.len() {
            let note = blocks[start].note;
            let end = blocks[start..]
                .iter()
                .position(|note_block| note_block.note != note)
                .map_or(blocks.len(), |other| start + other);
            let whole = (start > 0 || run.reaches_start) && (end < blocks.len() || run.reaches_end);
            if whole && let Some((_, named)) = self.notes.iter_mut().find(|(id, _)| *id == note) {
                *named = blocks[start..end]
                    .iter()
                    .map(|note_block| note_block.block.id())
                    .collect();
            }
            start = end;
        }
    }

    /// The blocks of the note numbered `note`, from 1, in order.
    pub fn blocks_of(&self, note: usize) -> Result<&[BlockId], String> {
        note.checked_sub(1)
            .and_then(|index| self.notes.get(index))
            .map(|(_, blocks)| blocks.as_slice())
            .ok_or_else(|| format!("the library has no note {note}"))
    }

    pub fn note(&self, note: usize) -> Result<NoteId, String> {
        note.checked_sub(1)
            .and_then(|index| self.notes.get(index))
            .map(|(id, _)| *id)
            .ok_or_else(|| format!("the library has no note {note}"))
    }

    /// The notebook a viewport anchor is saved for: the first the script gives its library.
    pub fn notebook_to_save_an_anchor_for(&self) -> Result<NotebookId, String> {
        self.notebooks_at_launch
            .first()
            .map(|(_, notebook)| *notebook)
            .ok_or_else(|| {
                "the script gives the library no notebook to save a viewport anchor for".to_owned()
            })
    }

    /// The notebook the script gives its library by this name, though a step may have deleted it since.
    pub fn notebook_named_at_launch(&self, name: &str) -> Option<NotebookId> {
        self.notebooks_at_launch
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, notebook)| *notebook)
    }

    pub fn block(&self, name: BlockName) -> Result<BlockId, String> {
        name.note
            .checked_sub(1)
            .and_then(|note| self.notes.get(note))
            .and_then(|(_, blocks)| blocks.get(name.block.checked_sub(1)?))
            .copied()
            .ok_or_else(|| format!("the library has no {name}"))
    }

    /// The blocks from `first` through `last`, in notebook order.
    pub fn blocks_from(&self, first: BlockName, last: BlockName) -> Result<Vec<BlockId>, String> {
        let (first_block, last_block) = (self.block(first)?, self.block(last)?);
        let in_order: Vec<BlockId> = self
            .notes
            .iter()
            .flat_map(|(_, blocks)| blocks.iter().copied())
            .collect();
        let place = |block| in_order.iter().position(|named| *named == block);
        match (place(first_block), place(last_block)) {
            (Some(start), Some(end)) if start <= end => Ok(in_order[start..=end].to_vec()),
            _ => Err(format!("{first} does not come before {last}")),
        }
    }

    pub fn name_of(&self, block: BlockId) -> Option<BlockName> {
        self.notes
            .iter()
            .enumerate()
            .find_map(|(note, (_, blocks))| {
                let index = blocks.iter().position(|named| *named == block)?;
                Some(BlockName {
                    note: note + 1,
                    block: index + 1,
                })
            })
    }
}
