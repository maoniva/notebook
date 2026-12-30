use host_contract::{HostRequest, HostTime};
use interface_kit::{DialogAnswer, DialogBody, FocusCause, TextInputUnderOverlay};
use notebook_editor::Action;
use notebook_model::NotebookId;
use notebook_notes_sidebar::{
    NoteDialogAsks, NotebookDialogAnswer, NotebookDialogKind, NotebookDialogScene,
    NotesSidebarDialog, NotesSidebarDialogAnswer,
};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;

impl NotebookShell {
    pub(super) fn dialog_or_settings_pane_shows(&self) -> bool {
        self.model.settings_pane_open() || self.sidebar_dialog_shows()
    }

    pub(super) fn sidebar_dialog_shows(&self) -> bool {
        self.sidebars.notes_sidebar_dialog.is_some()
            || (self.sidebars.note_actions.as_ref())
                .is_some_and(|open| open.shows.is_over_everything())
    }

    pub(super) fn open_dialog_about_current_notebook(
        &mut self,
        kind_about: fn(NotebookId) -> NotebookDialogKind,
        time: HostTime,
    ) {
        if let Some(current) = self.model.current_notebook() {
            self.open_notebook_dialog(kind_about(current), time);
        }
    }

    pub(super) fn open_notebook_dialog(&mut self, kind: NotebookDialogKind, time: HostTime) {
        let deleted_note_count = if matches!(kind, NotebookDialogKind::Delete(_)) {
            self.save(time);
            self.library.read_deleted_notes();
            u64::try_from(self.library.deleted_notes().len()).unwrap_or(u64::MAX)
        } else {
            0
        };
        let notebooks = self.library.notebooks();
        let scene = NotebookDialogScene {
            kind,
            notebooks: &notebooks,
            deleted_note_count,
        };
        self.show_notes_sidebar_dialog(NotesSidebarDialog::notebook(scene));
    }

    pub(super) fn open_note_dialog(&mut self, asks: NoteDialogAsks) {
        self.show_notes_sidebar_dialog(NotesSidebarDialog::note(asks));
    }

    pub(super) fn show_notes_sidebar_dialog(&mut self, dialog: NotesSidebarDialog) {
        if matches!(dialog.content.body, DialogBody::TextField { .. }) {
            self.end_composition_if_text_input_started();
        } else {
            self.end_composition_and_stop_text_input();
        }
        self.sidebars.notes_sidebar_dialog = Some(dialog);
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn follow_text_input_under_sidebar_dialog(
        &mut self,
        under_overlay: TextInputUnderOverlay,
    ) {
        if !self.sidebar_dialog_shows() {
            return;
        }
        match under_overlay {
            TextInputUnderOverlay::LeftAsItIs => {}
            TextInputUnderOverlay::HeldByItsField => {
                self.end_composition_and_hand_text_input_to_a_kit_field();
            }
            TextInputUnderOverlay::Stopped { .. } => self.end_composition_and_stop_text_input(),
        }
    }

    /// Carries out the answer of the dialog open on one of the notes sidebar's controls, which its views sent.
    pub fn answer_notes_sidebar_dialog(&mut self, answer: &DialogAnswer) {
        let time = self.last_event_time;
        let Some(answered) = (self.sidebars.notes_sidebar_dialog.as_ref())
            .filter(|_| self.notes_sidebar_dialog_applies_to_current_notebook())
            .and_then(|dialog| dialog.answer_of(answer))
        else {
            return;
        };
        self.sidebars.notes_sidebar_dialog = None;
        match answered {
            NotesSidebarDialogAnswer::Notebook(answer) => {
                self.take_notebook_dialog_answer(answer, time);
            }
            NotesSidebarDialogAnswer::Note(Some(asks)) => {
                self.carry_out_note_dialog(&asks, time);
            }
            NotesSidebarDialogAnswer::Note(None) => {}
        }
        self.take_typing_back();
        self.requests.push(HostRequest::Frame);
    }

    fn take_notebook_dialog_answer(&mut self, answer: NotebookDialogAnswer, time: HostTime) {
        let now = self.wall_time(time);
        match answer {
            NotebookDialogAnswer::Make(name) => {
                let notebook = self.new_ids.notebook_id(now);
                self.library.make_notebook(notebook, &name, now);
                self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
                self.apply_action(Action::FocusNotebookView(true), time);
                self.apply_action(Action::SwitchNotebook(notebook), time);
            }
            NotebookDialogAnswer::Rename(name) => {
                self.library.rename_current_notebook(&name, now);
                self.ask_for_the_save_wake();
            }
            NotebookDialogAnswer::Delete => self.delete_current_notebook(time),
            NotebookDialogAnswer::Cancel => {}
        }
    }

    fn delete_current_notebook(&mut self, time: HostTime) {
        let Some(current) = self.model.current_notebook() else {
            return;
        };
        let other = self
            .library
            .notebooks()
            .into_iter()
            .find(|notebook| notebook.id != current);
        let Some(other) = other else {
            return;
        };
        self.library.remove_notebook(current, self.wall_time(time));
        self.apply_action(Action::SwitchNotebook(other.id), time);
    }
}
