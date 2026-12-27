use notebook_editing::UndoSteps;
use notebook_model::NotebookId;
use notebook_store::{LaunchRequest, NotebookSummary, SavedChoices};

use crate::OpenLibrary;
use crate::untouched_notes::UntouchedNotes;

impl OpenLibrary {
    /// Every notebook of the library by name, as the read that opened the current one found them, with the current
    /// one's note count as it is now.
    #[must_use]
    pub fn notebooks(&self) -> Vec<NotebookSummary> {
        let mut notebooks = self.notebooks.clone();
        if let Some(open) = self.notebook.as_ref()
            && let Some(current) = notebooks.iter_mut().find(|listed| listed.id == open.id)
        {
            current.note_count = u64::try_from(open.notes.len()).unwrap_or(u64::MAX);
        }
        notebooks
    }

    /// Reads the notebook `request` names in place of the open one, waiting for storage: its notes, its viewport
    /// anchor and one screen of blocks around it, which become the loaded blocks. The undo steps of the notebook left
    /// are let go of, and so are its untouched notes, which no save held. Does nothing and says so while anything is unsaved, since an unsaved note belongs to the open
    /// notebook; its caller saves first.
    pub fn open_other_notebook(&mut self, request: LaunchRequest) -> bool {
        if self.saving.due().is_some() || request.notebook.is_none() {
            return false;
        }
        self.read_at_launch(request);
        self.wait_for_replies();
        self.undo_steps = UndoSteps::default();
        self.removed_notes.clear();
        self.untouched_notes = UntouchedNotes::default();
        self.deleted_notes = None;
        self.notes_deleted_by_steps.clear();
        self.block_at_place = None;
        self.notebook.is_some()
    }

    /// Notes that the person is now in `notebook`, to be saved with the next save as the notebook that opens at the
    /// next launch.
    pub const fn keep_current_notebook(&mut self, notebook: NotebookId) {
        let choices = self.saving.choices_to_keep();
        self.saving.keep_choices(SavedChoices {
            current_notebook: Some(notebook),
            ..choices
        });
    }
}
