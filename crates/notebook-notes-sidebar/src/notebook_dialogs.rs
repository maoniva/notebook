use interface_kit::{ControlId, DialogBody, DialogButton, DialogButtonKind, DialogContent};
use notebook_model::{NotebookId, NotebookNameProblem, NotebookSummary};

use crate::dialog_buttons::{CANCEL, CONFIRM};

/// The id the notebook dialogs are described with.
pub const NOTEBOOK_DIALOG: ControlId = ControlId::new("notebook dialog", 0);

/// Which notebook dialog shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotebookDialogKind {
    /// New Notebook…: asks for a name.
    New,
    /// Rename Notebook…: asks for a name, starting from the one this notebook has.
    Rename(NotebookId),
    /// Delete Notebook…: asks before this notebook is deleted.
    Delete(NotebookId),
}

impl NotebookDialogKind {
    /// The notebook it renames or deletes, or `None` when it makes one.
    #[must_use]
    pub const fn notebook(self) -> Option<NotebookId> {
        match self {
            Self::New => None,
            Self::Rename(notebook) | Self::Delete(notebook) => Some(notebook),
        }
    }
}

/// What a notebook dialog is shown about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotebookDialogScene<'a> {
    /// Which dialog it is.
    pub kind: NotebookDialogKind,
    /// Every notebook of the library.
    pub notebooks: &'a [NotebookSummary],
    /// How many of the notes of the notebook it asks about are in Recently Deleted, which deleting it deletes too.
    pub deleted_note_count: u64,
}

/// What a person answered in a notebook dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotebookDialogAnswer {
    /// Make a notebook with this name.
    Make(String),
    /// Give the current notebook this name.
    Rename(String),
    /// Delete the current notebook with its notes.
    Delete,
    /// Leave everything as it was.
    Cancel,
}

pub fn notebook_dialog_content(scene: NotebookDialogScene<'_>) -> DialogContent {
    let asked_about =
        (scene.notebooks.iter()).find(|notebook| Some(notebook.id) == scene.kind.notebook());
    let name = asked_about.map_or("", |notebook| notebook.name.as_str());
    let name_field = |text: &str| DialogBody::TextField {
        text: text.to_owned(),
        placeholder: "Name".to_owned(),
        label: "Name".to_owned(),
    };
    match scene.kind {
        NotebookDialogKind::New => DialogContent {
            id: NOTEBOOK_DIALOG,
            title: "New Notebook".to_owned(),
            message: None,
            body: name_field(""),
            buttons: vec![
                button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                button(CONFIRM, "Create", DialogButtonKind::Default),
            ],
        },
        NotebookDialogKind::Rename(_) => DialogContent {
            id: NOTEBOOK_DIALOG,
            title: "Rename Notebook".to_owned(),
            message: None,
            body: name_field(name),
            buttons: vec![
                button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                button(CONFIRM, "Rename", DialogButtonKind::Default),
            ],
        },
        NotebookDialogKind::Delete(_) => DialogContent {
            id: NOTEBOOK_DIALOG,
            title: format!("Delete “{name}”?"),
            message: Some(deleted_for_good(
                asked_about.map_or(0, |notebook| notebook.note_count) + scene.deleted_note_count,
            )),
            body: DialogBody::Nothing,
            buttons: vec![
                button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                button(CONFIRM, "Delete", DialogButtonKind::Destructive),
            ],
        },
    }
}

fn button(key: u32, label: &str, kind: DialogButtonKind) -> DialogButton {
    DialogButton {
        key,
        label: label.to_owned(),
        kind,
    }
}

fn deleted_for_good(note_count: u64) -> String {
    match note_count {
        0 => "It holds no notes. It is deleted for good, and cannot be brought back.".to_owned(),
        1 => "Its 1 note is deleted with it, for good, and cannot be brought back.".to_owned(),
        count => {
            format!("Its {count} notes are deleted with it, for good, and cannot be brought back.")
        }
    }
}

pub fn problem_words(problem: &NotebookNameProblem) -> String {
    match problem {
        NotebookNameProblem::Empty => "A notebook needs a name.".to_owned(),
        NotebookNameProblem::Taken(other) => {
            format!("There is already a notebook named “{other}”.")
        }
    }
}
