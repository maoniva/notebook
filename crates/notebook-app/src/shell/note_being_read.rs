use host_contract::{HostRequest, HostTime};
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

    pub(super) fn go_to_note_acted_in(&mut self, before: &Watched, did_anything: bool) {
        let action = &before.action;
        let selection_changed = self.model.selection() != before.model.selection();
        let is_repeated_by_platform =
            matches!(action, Action::SelectFromPlatform(_)) && !selection_changed;
        if !action.is_made_at_selection_head() || is_repeated_by_platform {
            return;
        }
        let Some(note) = self
            .model
            .text_selection()
            .and_then(|selection| self.note_of_block(selection.head.block))
        else {
            return;
        };
        let may_leave_note_off_screen = action.named().is_some();
        let goes_to_note = !may_leave_note_off_screen
            || ((did_anything || selection_changed) && self.viewport_shows_text_of(note));
        if goes_to_note && self.notebook_view_scrolling.note_gone_to() != Some(note) {
            self.notebook_view_scrolling.remember_note_gone_to(note);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn apply_action_keeping_note_gone_to(&mut self, action: Action, time: HostTime) {
        let gone_to = self.notebook_view_scrolling.note_gone_to();
        self.apply_action(action, time);
        self.notebook_view_scrolling.put_back_note_gone_to(gone_to);
    }

    fn viewport_shows_text_of(&self, note: NoteId) -> bool {
        self.view.as_ref().is_some_and(|view| {
            view.note_contents_overlapping(view.viewport_offset(), view.viewport_bottom())
                .iter()
                .any(|content| content.note == note)
        })
    }
}
