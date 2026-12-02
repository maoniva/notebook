use host_contract::{HostEvent, HostTime};
use interface_kit::{
    ControlId, Dialog, DialogBody, DialogButton, DialogButtonKind, DialogContent, DialogResponse,
    FieldHost, Theme,
};
use notebook_model::NoteId;

use crate::dialog_buttons::{CANCEL, CONFIRM};

/// The id the note dialogs are described with.
pub const NOTE_DIALOG: ControlId = ControlId::new("note dialog", 0);

const BLANK_NOTE: &str = "New Note";

/// What a note dialog asks before it is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteDialogAsks {
    /// Whether to move a note that holds text to Recently Deleted, named by its note preview.
    Delete {
        /// The note.
        note: NoteId,
        /// Its note preview, `None` for a blank note.
        preview: Option<String>,
    },
    /// Whether to delete a note in Recently Deleted for good, named by its note preview.
    DeletePermanently {
        /// The note.
        note: NoteId,
        /// Its note preview, `None` for a blank note.
        preview: Option<String>,
    },
    /// Whether to delete every note in Recently Deleted for good.
    DeleteAll,
}

/// The dialogs that ask before a note leaves the notebook view or is deleted for good, opened from the note list.
///
/// Each names what it deletes, says whether it can be brought back, and starts with the focus on Cancel. A press of
/// the destructive button answers what it asked.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteDialog {
    asks: NoteDialogAsks,
    dialog: Dialog,
}

impl NoteDialog {
    /// Shows the dialog that asks `asks` at `time`.
    #[must_use]
    pub fn show(asks: NoteDialogAsks, theme: Theme, time: HostTime) -> Self {
        let named = |preview: &Option<String>| preview.as_deref().unwrap_or(BLANK_NOTE).to_owned();
        let (title, message, confirm) = match &asks {
            NoteDialogAsks::Delete { preview, .. } => (
                format!("Delete “{}”?", named(preview)),
                "You can restore it from Recently Deleted.",
                "Delete",
            ),
            NoteDialogAsks::DeletePermanently { preview, .. } => (
                format!("Permanently Delete “{}”?", named(preview)),
                "This cannot be undone.",
                "Delete Permanently",
            ),
            NoteDialogAsks::DeleteAll => (
                "Permanently Delete All?".to_owned(),
                "This cannot be undone.",
                "Delete All",
            ),
        };
        let content = DialogContent {
            id: NOTE_DIALOG,
            title,
            message: Some(message.to_owned()),
            body: DialogBody::Nothing,
            buttons: vec![
                DialogButton {
                    key: CANCEL,
                    label: "Cancel".to_owned(),
                    kind: DialogButtonKind::Cancel,
                },
                DialogButton {
                    key: CONFIRM,
                    label: confirm.to_owned(),
                    kind: DialogButtonKind::Destructive,
                },
            ],
        };
        Self {
            asks,
            dialog: Dialog::show(content, theme, time),
        }
    }

    /// The kit's dialog, to place, draw and describe.
    #[must_use]
    pub const fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    /// The kit's dialog, to place and close.
    pub const fn dialog_mut(&mut self) -> &mut Dialog {
        &mut self.dialog
    }

    /// Takes an event while it is open, which is offered every event first, and says what was confirmed once its
    /// destructive button is pressed, or that it was cancelled, as `Some(None)`.
    pub fn handle_event(
        &mut self,
        event: &HostEvent,
        host: FieldHost,
    ) -> (DialogResponse, Option<Option<NoteDialogAsks>>) {
        let dialog = self.dialog.handle_event(event, host);
        let answer = dialog
            .pressed
            .map(|pressed| (pressed == CONFIRM).then(|| self.asks.clone()));
        (dialog, answer)
    }
}
