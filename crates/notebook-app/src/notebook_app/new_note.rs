use notebook_editing::{Edit, plan_edit};
use notebook_editor::Action;
use notebook_model::{NoteId, Selection, TextOffset, TextPosition};

use super::NotebookApp;

impl NotebookApp {
    /// The name of the open notebook, or `None` until the read at launch is taken in.
    ///
    /// A host sees no notebook's name, so this is how a script sees the name an empty library's first notebook got.
    #[must_use]
    pub fn notebook_name(&self) -> Option<&str> {
        self.library
            .notebook()
            .map(|notebook| notebook.name.as_str())
    }

    /// The selection of the open dialog's text field while it has the focus, in UTF-8 bytes of its text.
    #[must_use]
    pub const fn dialog_field_selection(&self) -> Option<host_contract::InputSelection> {
        None
    }

    pub(super) fn give_empty_library_its_first_note(&mut self) {
        if self.host_state.is_none() {
            return;
        }
        if self.library.holds_no_notebook() {
            let created = self.wall_time(self.last_event_time);
            let notebook = self.new_ids.notebook_id(created);
            self.library.make_first_notebook(notebook, created);
        }
        let holds_no_note = self
            .library
            .notebook()
            .is_some_and(|notebook| notebook.notes.is_empty());
        if holds_no_note && self.add_note().is_some() {
            self.start_text_input();
            self.raise_keyboard();
        }
    }

    fn add_note(&mut self) -> Option<(NoteId, TextPosition)> {
        let created = self.wall_time(self.last_event_time);
        let note = self.new_ids.note_id(created);
        let block = self.new_ids.block_id(created);
        let caret = TextPosition::new(block, TextOffset::START);
        let before = self
            .model
            .selection()
            .unwrap_or_else(|| Selection::caret(caret));
        let planned = plan_edit(
            &Edit::AddNote { note, block },
            self.library.loaded_run(),
            before,
        )
        .ok()?;
        self.library.end_undo_step();
        self.apply_with_layout(&planned.patch, |library, time| {
            library.apply(&planned.patch, time);
        });
        self.apply_action(Action::PlaceCaretAtLaunch(caret), self.last_event_time);
        Some((note, caret))
    }
}
