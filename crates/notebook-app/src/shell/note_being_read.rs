use notebook_model::NoteId;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn note_being_read(&self) -> Option<NoteId> {
        let view = self.view.as_ref()?;
        view.viewport_anchor()?;
        self.notebook_view_scrolling
            .note_gone_to
            .filter(|gone_to| view.notes().iter().any(|entry| entry.id == *gone_to))
            .or_else(|| view.note_being_read())
    }

    pub(super) fn note_of_selection(&self) -> Option<NoteId> {
        let selection = self.model.text_selection()?;
        let note = self.note_of_block(selection.head.block)?;
        (self.note_of_block(selection.anchor.block) == Some(note)).then_some(note)
    }

    pub(super) fn go_to_note_of_selection_moved_from(&mut self, before: Option<NoteId>) {
        let now = self.note_of_selection();
        if now.is_some() && now != before {
            self.notebook_view_scrolling.note_gone_to = now;
        }
    }
}
