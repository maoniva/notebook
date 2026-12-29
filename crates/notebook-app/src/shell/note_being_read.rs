use host_contract::{HostRequest, HostTime};
use notebook_editor::{Action, Applied, Ask, GoesToNote};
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

    pub(super) fn did_something_for_person(&self, applied: &Applied, before: &Watched) -> bool {
        let typing_format = self.model.fields().typing_format;
        !applied.changes.is_empty()
            || applied
                .asks
                .iter()
                .any(|ask| !matches!(ask, Ask::TellTextInputAfterTyping))
            || self.model.selection() != before.model.selection()
            || self.model.composition() != before.model.composition()
            || (typing_format.is_some() && typing_format != before.model.fields().typing_format)
    }

    pub(super) fn mark_note_acted_in(&mut self, action: &Action, did_something: bool) {
        let Some(note) = self
            .model
            .text_selection()
            .and_then(|selection| self.note_of_block(selection.head.block))
        else {
            return;
        };
        let goes_to_note = match action.goes_to_note_of_selection_head() {
            GoesToNote::Never => false,
            GoesToNote::Always => true,
            GoesToNote::WhenItDoesSomething => did_something,
            GoesToNote::WhenItDoesSomethingInView => {
                did_something && self.viewport_shows_text_of(note)
            }
        };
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
