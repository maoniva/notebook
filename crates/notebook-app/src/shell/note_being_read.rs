use host_contract::HostTime;
use notebook_editor::Action;
use notebook_model::NoteId;

use super::NotebookShell;
use super::applying::Watched;

impl NotebookShell {
    pub(super) fn note_being_read(&self) -> Option<NoteId> {
        let view = self.view.as_ref()?;
        view.viewport_anchor()?;
        self.notebook_view_scrolling
            .note_gone_to()
            .filter(|gone_to| view.notes().iter().any(|entry| entry.id == *gone_to))
            .or_else(|| view.note_at_reading_line())
    }

    pub(super) fn go_to_note_acted_in(&mut self, before: &Watched) {
        let platform_repeats_selection = matches!(before.action, Action::SelectFromPlatform(_))
            && self.model.selection() == before.model.selection();
        if !before.action.is_made_at_selection_head() || platform_repeats_selection {
            return;
        }
        let head_note = self
            .model
            .text_selection()
            .and_then(|selection| self.note_of_block(selection.head.block));
        if let Some(note) = head_note.filter(|note| self.viewport_shows_text_of(*note)) {
            self.notebook_view_scrolling.go_to_note(note);
        }
    }

    pub(super) fn apply_action_going_to_no_note(&mut self, action: Action, time: HostTime) {
        let gone_to = self.notebook_view_scrolling.note_gone_to();
        self.apply_action(action, time);
        self.notebook_view_scrolling.forget_note_gone_to();
        if let Some(note) = gone_to {
            self.notebook_view_scrolling.go_to_note(note);
        }
    }

    fn viewport_shows_text_of(&self, note: NoteId) -> bool {
        self.view.as_ref().is_some_and(|view| {
            view.note_contents_overlapping(view.viewport_offset(), view.viewport_bottom())
                .iter()
                .any(|content| content.note == note)
        })
    }
}
