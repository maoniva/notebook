use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HostEvent, HostEventKind, HostRequest,
    HostTime, InputSelection, PLAIN_TEXT_FORMAT, ServiceRequest, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{ControlDescriptions, Dialog, DialogResponse, FieldClipboard, FieldHost};
use notebook_model::NoteId;

use super::NotebookShell;

/// The one dialog that shows over everything: the calendar that sets a note's written day as a finger shows it.
#[derive(Clone, Debug)]
pub enum OpenDialog {
    /// The calendar of a note's written day, in a dialog.
    WrittenDate {
        /// The note.
        note: NoteId,
        /// The dialog.
        dialog: Dialog,
    },
}

impl OpenDialog {
    pub const fn dialog(&self) -> &Dialog {
        match self {
            Self::WrittenDate { dialog, .. } => dialog,
        }
    }

    pub const fn dialog_mut(&mut self) -> &mut Dialog {
        match self {
            Self::WrittenDate { dialog, .. } => dialog,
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
        }
    }
}

impl NotebookShell {
    /// The selection of the open dialog's text field while it has the focus, in UTF-8 bytes of its text.
    #[must_use]
    pub fn dialog_field_selection(&self) -> Option<InputSelection> {
        self.sidebars
            .open_dialog
            .as_ref()
            .and_then(|shown| shown.dialog().field_selection())
    }

    pub(super) fn show_dialog(&mut self, dialog: OpenDialog) {
        self.end_composition_and_stop_text_input();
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
        if let Some(DialogAnswer::WrittenDate { note, day }) = answer {
            self.take_written_date_answer(note, day, event.time);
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
            if let Some(changes) = response.tell_text_input {
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
            }
            self.requests.push(HostRequest::Frame);
        }
    }

    fn field_host(&self) -> Option<FieldHost> {
        let state = self.host_state?;
        Some(FieldHost::from_state(&state))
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
    WrittenDate { note: NoteId, day: Option<i32> },
}
