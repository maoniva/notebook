use notebook_model::NoteId;

use super::NotebookShell;

impl NotebookShell {
    /// The note the person went to last, until they scroll the notebook view, and otherwise the one the viewport is
    /// at.
    pub(super) fn note_being_read(&self) -> Option<NoteId> {
        let view = self.view.as_ref()?;
        view.viewport_anchor()?;
        self.note_gone_to
            .filter(|gone_to| view.notes().iter().any(|entry| entry.id == *gone_to))
            .or_else(|| view.note_being_read())
    }

    /// The note the whole selection lies in, or `None` when it reaches over several.
    pub(super) fn note_of_selection(&self) -> Option<NoteId> {
        let selection = self.model.text_selection()?;
        let note = self.note_of_block(selection.head.block)?;
        (self.note_of_block(selection.anchor.block) == Some(note)).then_some(note)
    }

    pub(super) fn go_to_note_of_selection_moved_from(&mut self, before: Option<NoteId>) {
        let now = self.note_of_selection();
        if now.is_some() && now != before {
            self.note_gone_to = now;
        }
    }
}
