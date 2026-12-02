use notebook_model::{ListNumbering, NotebookId, Time};
use notebook_store::NotebookToPut;

use crate::{OpenLibrary, OpenNotebook};

const FIRST_NOTEBOOK_NAME: &str = "Notebook";

impl OpenLibrary {
    /// Whether the read at launch found no notebook in the library, and none has been made since.
    #[must_use]
    pub const fn holds_no_notebook(&self) -> bool {
        self.found_no_notebook && self.notebook.is_none()
    }

    /// Makes the first notebook of a library that holds none, named "Notebook" and made at `created`, with no note.
    /// It is unsaved until a save is answered. Does nothing unless [`OpenLibrary::holds_no_notebook`].
    pub fn make_first_notebook(&mut self, id: NotebookId, created: Time) {
        if !self.holds_no_notebook() {
            return;
        }
        let name = FIRST_NOTEBOOK_NAME.to_owned();
        self.saving.keep_new_notebook(NotebookToPut {
            id,
            name: name.clone(),
            created,
        });
        self.notebooks = vec![notebook_store::NotebookSummary {
            id,
            name: name.clone(),
            note_count: 0,
        }];
        self.notebook = Some(OpenNotebook {
            id,
            name,
            notes: Vec::new(),
            viewport_anchor: None,
        });
        self.loaded_blocks.clear();
        self.list_numbering_before_loaded = ListNumbering::default();
        self.reaches_start = true;
        self.reaches_end = true;
    }
}
