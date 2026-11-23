use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HostEvent, HostEventKind, HostRequest,
    HostTime, InputSelection, PLAIN_TEXT_FORMAT, ServiceRequest, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{ControlDescriptions, FieldClipboard, FieldHost, FocusCause};
use notebook_editor::Action;
use notebook_notes_sidebar::{NotebookDialog, NotebookDialogAnswer, NotebookDialogKind};

use super::NotebookApp;
use super::keyboard_focus::NOTEBOOK_VIEW;

impl NotebookApp {
    /// The selection of the open dialog's text field while it has the focus, in UTF-8 bytes of its text.
    #[must_use]
    pub fn dialog_field_selection(&self) -> Option<InputSelection> {
        self.sidebars
            .notebook_dialog
            .as_ref()
            .and_then(|shown| shown.dialog().field_selection())
    }

    pub(super) fn open_notebook_dialog(&mut self, kind: NotebookDialogKind, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let theme = super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer);
        let notebooks = self.library.notebooks();
        let current = self.model.current_notebook();
        let dialog = NotebookDialog::show(kind, (&notebooks, current), theme, time);
        if self.text_input_started {
            self.end_composition_for_own_change();
            self.text_input_started = false;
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
        self.sidebars.notebook_dialog = Some(dialog);
        self.place_notebook_dialog();
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn notebook_dialog_shows(&self) -> bool {
        self.sidebars
            .notebook_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().is_open())
    }

    pub(super) fn notebook_dialog_document(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.sidebars
            .notebook_dialog
            .as_mut()
            .and_then(|shown| shown.dialog_mut().text_input())
    }

    pub(super) fn notebook_dialog_takes_event(
        &mut self,
        event: &HostEvent,
    ) -> Option<EventOutcome> {
        if !self.notebook_dialog_shows() {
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
        self.place_notebook_dialog();
        let shown = self.sidebars.notebook_dialog.as_mut()?;
        let response = shown.handle_event(event, host);
        self.requests.push(HostRequest::Frame);
        if let Some(changes) = response.dialog.tell_text_input {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        match response.dialog.clipboard {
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
        if let Some(answer) = response.answer {
            self.take_notebook_dialog_answer(answer, event.time);
        }
        Some(if response.dialog.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        })
    }

    pub(super) fn paste_into_notebook_dialog(&mut self, text: &str) {
        if let Some(shown) = self.sidebars.notebook_dialog.as_mut() {
            let response = shown.dialog_mut().paste(text);
            shown.check_name();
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
        if let Some(shown) = self.sidebars.notebook_dialog.as_mut() {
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

    pub(super) fn place_notebook_dialog(&mut self) {
        let Some(state) = self.host_state else {
            return;
        };
        let Some(shown) = self.sidebars.notebook_dialog.as_mut() else {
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
        shown.check_name();
        shown.dialog_mut().place((area, room), &mut self.fonts);
    }

    pub(super) fn advance_notebook_dialog(&mut self, time: HostTime) {
        self.sidebars.notebook_dialog_time = self.sidebars.notebook_dialog_time.max(time);
        self.place_notebook_dialog();
        if self
            .sidebars
            .notebook_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().is_gone(time))
        {
            self.sidebars.notebook_dialog = None;
        }
    }

    pub(super) fn drain_notebook_dialog_requests(&mut self) {
        if let Some(shown) = self.sidebars.notebook_dialog.as_ref() {
            shown
                .dialog()
                .drain_requests(self.sidebars.notebook_dialog_time, &mut self.requests);
        }
    }

    pub(super) fn notebook_dialog_text_contains(&self, point: Point) -> bool {
        self.sidebars
            .notebook_dialog
            .as_ref()
            .is_some_and(|shown| shown.dialog().text_contains(point))
    }

    pub(super) fn draw_notebook_dialog(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some(shown) = self.sidebars.notebook_dialog.as_ref() {
            shown.dialog().draw(time, display_list);
        }
    }

    pub(super) fn describe_notebook_dialog(&self, descriptions: &mut ControlDescriptions) {
        if let Some(shown) = self.sidebars.notebook_dialog.as_ref() {
            shown.dialog().describe(None, descriptions);
        }
    }
}
