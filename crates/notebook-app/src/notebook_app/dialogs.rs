use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HostEvent, HostEventKind, HostRequest,
    HostTime, InputSelection, PLAIN_TEXT_FORMAT, ServiceRequest, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{
    ControlDescriptions, Dialog, DialogResponse, FieldClipboard, FieldHost, FocusCause,
};
use notebook_editor::Action;
use notebook_model::NoteId;
use notebook_notes_sidebar::{
    LibraryNotebooks, NoteDialog, NoteDialogAsks, NotebookDialog, NotebookDialogAnswer,
    NotebookDialogKind, NotebookDialogScene,
};

use super::NotebookApp;
use super::keyboard_focus::NOTEBOOK_VIEW;

/// The one dialog that shows, over everything: one that makes, renames or deletes a notebook, the calendar that sets
/// a note's written day as a finger shows it, or one that asks before a note is deleted.
#[derive(Clone, Debug)]
pub enum OpenDialog {
    /// A dialog of the notebook switcher's.
    Notebook(NotebookDialog),
    /// The calendar of a note's written day, in a dialog.
    WrittenDate {
        /// The note.
        note: NoteId,
        /// The dialog.
        dialog: Dialog,
    },
    /// A dialog of the note list's that asks before a note is deleted.
    Note(NoteDialog),
}

impl OpenDialog {
    pub const fn dialog(&self) -> &Dialog {
        match self {
            Self::Notebook(shown) => shown.dialog(),
            Self::WrittenDate { dialog, .. } => dialog,
            Self::Note(shown) => shown.dialog(),
        }
    }

    pub const fn dialog_mut(&mut self) -> &mut Dialog {
        match self {
            Self::Notebook(shown) => shown.dialog_mut(),
            Self::WrittenDate { dialog, .. } => dialog,
            Self::Note(shown) => shown.dialog_mut(),
        }
    }
}

impl OpenDialog {
    fn answer(
        &mut self,
        event: &HostEvent,
        host: FieldHost,
    ) -> (DialogResponse, Option<DialogAnswer>) {
        match self {
            Self::Notebook(shown) => {
                let response = shown.handle_event(event, host);
                (response.dialog, response.answer.map(DialogAnswer::Notebook))
            }
            Self::WrittenDate { note, dialog } => {
                let response = dialog.handle_event(event, host);
                let answer = response.pressed.map(|pressed| DialogAnswer::WrittenDate {
                    note: *note,
                    day: (pressed == super::note_actions::SET_BUTTON)
                        .then(|| dialog.chosen_day())
                        .flatten()
                        .map(interface_kit::CalendarDay::days_since_epoch),
                });
                (response, answer)
            }
            Self::Note(shown) => {
                let (response, answer) = shown.handle_event(event, host);
                (response, answer.map(DialogAnswer::Note))
            }
        }
    }
}

impl NotebookApp {
    /// The selection of the open dialog's text field while it has the focus, in UTF-8 bytes of its text.
    #[must_use]
    pub fn dialog_field_selection(&self) -> Option<InputSelection> {
        self.sidebars
            .open_dialog
            .as_ref()
            .and_then(|shown| shown.dialog().field_selection())
    }

    pub(super) fn open_notebook_dialog(&mut self, kind: NotebookDialogKind, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let theme = super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer);
        let deleted_note_count = if kind == NotebookDialogKind::Delete {
            self.save(time);
            self.library.read_deleted_notes();
            u64::try_from(self.library.deleted_notes().len()).unwrap_or(u64::MAX)
        } else {
            0
        };
        let notebooks = self.library.notebooks();
        let scene = NotebookDialogScene {
            kind,
            notebooks: LibraryNotebooks {
                all: &notebooks,
                current: self.model.current_notebook(),
            },
            deleted_note_count,
        };
        let dialog = NotebookDialog::show(scene, theme, time);
        self.show_dialog(OpenDialog::Notebook(dialog));
    }

    pub(super) fn open_note_dialog(&mut self, asks: NoteDialogAsks, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let theme = super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer);
        self.show_dialog(OpenDialog::Note(NoteDialog::show(asks, theme, time)));
    }

    pub(super) fn show_dialog(&mut self, dialog: OpenDialog) {
        if self.text_input.started {
            self.end_composition_for_own_change();
            self.text_input.started = false;
            self.text_input.keyboard_wanted_at_start = false;
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Stop));
        }
        if let Some(content_type) = dialog.dialog().content_type() {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Start {
                    content_type,
                    scroller: None,
                }));
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::RaiseKeyboard));
        }
        self.sidebars.open_dialog = Some(dialog);
        self.place_dialog();
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn dialog_shows(&self) -> bool {
        self.sidebars
            .open_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().is_open())
    }

    pub(super) fn dialog_document(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.sidebars
            .open_dialog
            .as_mut()
            .and_then(|shown| shown.dialog_mut().text_input())
    }

    pub(super) fn dialog_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if !self.dialog_shows() {
            return None;
        }
        let offered = matches!(
            event.kind,
            HostEventKind::Pointer(_)
                | HostEventKind::Key(_)
                | HostEventKind::TextCommand(_)
                | HostEventKind::Scroll(_)
                | HostEventKind::EditMenuWanted { .. }
                | HostEventKind::PlatformPasteControlPressed
        );
        if !offered {
            return None;
        }
        let host = self.field_host()?;
        self.place_dialog();
        let (response, answer) = self.sidebars.open_dialog.as_mut()?.answer(event, host);
        self.requests.push(HostRequest::Frame);
        if let Some(changes) = response.tell_text_input {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        match response.clipboard {
            Some(FieldClipboard::Write(text)) => {
                let content = ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text(&text)],
                };
                self.ask_for_service(ServiceRequest::WriteClipboard(content));
            }
            Some(FieldClipboard::Read) => {
                let id = self.ask_for_service(ServiceRequest::ReadClipboard {
                    formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
                });
                self.clipboard.field_paste = Some(id);
            }
            None => {}
        }
        match answer {
            Some(DialogAnswer::Notebook(answer)) => {
                self.take_notebook_dialog_answer(answer, event.time);
            }
            Some(DialogAnswer::WrittenDate { note, day }) => {
                self.take_written_date_answer(note, day, event.time);
            }
            Some(DialogAnswer::Note(asks)) => self.take_note_dialog_answer(asks, event.time),
            None => {}
        }
        Some(if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        })
    }

    pub(super) fn paste_into_dialog(&mut self, text: &str) {
        if let Some(shown) = self.sidebars.open_dialog.as_mut() {
            let response = shown.dialog_mut().paste(text);
            if let OpenDialog::Notebook(shown) = shown {
                shown.check_name();
            }
            if let Some(changes) = response.tell_text_input {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
            }
            self.requests.push(HostRequest::Frame);
        }
    }

    fn field_host(&self) -> Option<FieldHost> {
        let state = self.host_state?;
        Some(FieldHost {
            key_conventions: state.abilities.key_conventions,
            double_click_interval: state.preferences.double_click_interval,
            draws_caret: state.abilities.draws_caret,
            draws_selection: state.abilities.draws_selection,
        })
    }

    fn take_notebook_dialog_answer(&mut self, answer: NotebookDialogAnswer, time: HostTime) {
        if let Some(OpenDialog::Notebook(shown)) = self.sidebars.open_dialog.as_mut() {
            let had_field = shown.kind() != NotebookDialogKind::Delete;
            shown.dialog_mut().close(time);
            if had_field {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Stop));
            }
        }
        let now = self.wall_time(time);
        match answer {
            NotebookDialogAnswer::Make(name) => {
                let notebook = self.new_ids.notebook_id(now);
                self.library.make_notebook(notebook, &name, now);
                self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::App);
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
        if self.keyboard_focus.focused() == NOTEBOOK_VIEW {
            self.start_text_input();
        }
        self.requests.push(HostRequest::Frame);
    }

    fn take_note_dialog_answer(&mut self, asks: Option<NoteDialogAsks>, time: HostTime) {
        if let Some(shown) = self.sidebars.open_dialog.as_mut() {
            shown.dialog_mut().close(time);
        }
        if let Some(asks) = asks {
            self.carry_out_note_dialog(&asks, time);
        }
        if self.keyboard_focus.focused() == NOTEBOOK_VIEW {
            self.start_text_input();
        }
        self.requests.push(HostRequest::Frame);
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

    pub(super) fn place_dialog(&mut self) {
        let Some(state) = self.host_state else {
            return;
        };
        let Some(shown) = self.sidebars.open_dialog.as_mut() else {
            return;
        };
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        let covered = state.area.covered;
        let bottom = state
            .area
            .keyboard
            .map_or(area.size.height - covered.bottom, |keyboard| {
                keyboard.origin.y.min(area.size.height - covered.bottom)
            });
        let room = Rect::new(
            Point::new(covered.left, covered.top),
            Size::new(
                (area.size.width - covered.left - covered.right).max(0.0),
                (bottom - covered.top).max(0.0),
            ),
        );
        if let OpenDialog::Notebook(shown) = shown {
            shown.check_name();
        }
        shown.dialog_mut().place(area, room, &mut self.fonts);
    }

    pub(super) fn advance_dialog(&mut self, time: HostTime) {
        self.sidebars.dialog_time = self.sidebars.dialog_time.max(time);
        self.place_dialog();
        if self
            .sidebars
            .open_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().is_gone(time))
        {
            self.sidebars.open_dialog = None;
        }
    }

    pub(super) fn drain_dialog_requests(&mut self) {
        if let Some(shown) = self.sidebars.open_dialog.as_ref() {
            shown
                .dialog()
                .drain_requests(self.sidebars.dialog_time, &mut self.requests);
        }
    }

    pub(super) fn dialog_text_contains(&self, point: Point) -> bool {
        self.sidebars
            .open_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().text_contains(point))
    }

    pub(super) fn draw_dialog(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some(shown) = self.sidebars.open_dialog.as_ref() {
            shown.dialog().draw(time, display_list);
        }
    }

    pub(super) fn describe_dialog(&self, descriptions: &mut ControlDescriptions) {
        if let Some(shown) = self.sidebars.open_dialog.as_ref() {
            shown.dialog().describe(None, descriptions);
        }
    }
}

enum DialogAnswer {
    Notebook(NotebookDialogAnswer),
    WrittenDate { note: NoteId, day: Option<i32> },
    Note(Option<NoteDialogAsks>),
}
