use std::collections::HashMap;

use notebook_model::{BlockId, NoteBlock, NoteId, NotebookId};
use notebook_store::{NoteToPut, NotebookToPut};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub notebooks: Vec<NotebookToPut>,
    pub notebooks_to_remove: Vec<NotebookId>,
    pub blocks: Vec<(BlockId, Option<NoteBlock>)>,
    pub block_places: HashMap<BlockId, usize>,
    pub notes: Vec<NoteId>,
    pub notes_outside: Vec<NoteToPut>,
    pub notes_to_remove: Vec<NoteId>,
}

impl Changes {
    pub const fn is_empty(&self) -> bool {
        self.notebooks.is_empty()
            && self.notebooks_to_remove.is_empty()
            && self.blocks.is_empty()
            && self.notes.is_empty()
            && self.notes_outside.is_empty()
            && self.notes_to_remove.is_empty()
    }

    pub fn put_notebook(&mut self, notebook: NotebookToPut) {
        self.notebooks.retain(|put| put.id != notebook.id);
        self.notebooks_to_remove
            .retain(|removed| *removed != notebook.id);
        self.notebooks.push(notebook);
    }

    pub fn remove_notebook(&mut self, notebook: NotebookId) {
        self.notebooks.retain(|put| put.id != notebook);
        if !self.notebooks_to_remove.contains(&notebook) {
            self.notebooks_to_remove.push(notebook);
        }
    }

    pub fn change_block(&mut self, block: BlockId, put: Option<NoteBlock>) {
        if let Some(&place) = self.block_places.get(&block) {
            self.blocks[place].1 = put;
        } else {
            self.block_places.insert(block, self.blocks.len());
            self.blocks.push((block, put));
        }
    }

    pub fn change_note(&mut self, note: NoteId) {
        self.notes_to_remove.retain(|removed| *removed != note);
        self.notes_outside.retain(|outside| outside.id != note);
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    pub fn remove_note(&mut self, note: NoteId) {
        self.notes.retain(|changed| *changed != note);
        self.notes_outside.retain(|outside| outside.id != note);
        if !self.notes_to_remove.contains(&note) {
            self.notes_to_remove.push(note);
        }
    }

    pub fn put_note_outside(&mut self, put: NoteToPut) {
        self.notes.retain(|changed| *changed != put.id);
        self.notes_to_remove.retain(|removed| *removed != put.id);
        self.notes_outside.retain(|outside| outside.id != put.id);
        self.notes_outside.push(put);
    }

    pub fn put_under(&mut self, newer: Self) {
        let mut merged = std::mem::take(self);
        for notebook in newer.notebooks {
            merged.put_notebook(notebook);
        }
        for notebook in newer.notebooks_to_remove {
            merged.remove_notebook(notebook);
        }
        for (block, put) in newer.blocks {
            merged.change_block(block, put);
        }
        for note in newer.notes {
            merged.change_note(note);
        }
        for put in newer.notes_outside {
            merged.put_note_outside(put);
        }
        for note in newer.notes_to_remove {
            merged.remove_note(note);
        }
        *self = merged;
    }

    /// Forgets every change `newer` makes to the same notebook, note or block, since `newer` holds a later one.
    pub fn forget_what_is_in(&mut self, newer: &Self) {
        let notebook_in_newer = |notebook: NotebookId| {
            newer.notebooks.iter().any(|put| put.id == notebook)
                || newer.notebooks_to_remove.contains(&notebook)
        };
        let note_in_newer = |note: NoteId| {
            newer.notes.contains(&note)
                || newer.notes_to_remove.contains(&note)
                || newer.notes_outside.iter().any(|put| put.id == note)
        };
        self.notebooks.retain(|put| !notebook_in_newer(put.id));
        self.notebooks_to_remove
            .retain(|notebook| !notebook_in_newer(*notebook));
        self.notes.retain(|note| !note_in_newer(*note));
        self.notes_to_remove.retain(|note| !note_in_newer(*note));
        self.notes_outside.retain(|put| !note_in_newer(put.id));
        self.blocks
            .retain(|(block, _)| !newer.block_places.contains_key(block));
        self.block_places = self
            .blocks
            .iter()
            .enumerate()
            .map(|(place, (block, _))| (*block, place))
            .collect();
    }

    pub fn change_of(&self, block: BlockId) -> Option<&Option<NoteBlock>> {
        self.block_places
            .get(&block)
            .map(|&place| &self.blocks[place].1)
    }
}
