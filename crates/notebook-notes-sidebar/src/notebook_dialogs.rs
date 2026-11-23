use host_contract::{HostEvent, HostTime};
use interface_kit::{
    ControlId, Dialog, DialogBody, DialogButton, DialogButtonKind, DialogContent, DialogResponse,
    FieldHost, Theme,
};
use notebook_model::{NotebookNameProblem, notebook_name};

use crate::LibraryNotebooks;

/// The id the notebook dialogs are described with.
pub const NOTEBOOK_DIALOG: ControlId = ControlId::new("notebook dialog", 0);

const CANCEL: u32 = 0;
const CONFIRM: u32 = 1;

/// Which notebook dialog shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotebookDialogKind {
    /// New Notebook…: asks for a name.
    New,
    /// Rename Notebook…: asks for a name, starting from the current one.
    Rename,
    /// Delete Notebook…: asks first.
    Delete,
}

/// What a notebook dialog is shown about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotebookDialogScene<'a> {
    /// Which dialog it is.
    pub kind: NotebookDialogKind,
    /// Every notebook of the library and the current one, which the dialog is about.
    pub notebooks: LibraryNotebooks<'a>,
    /// How many of the current notebook's notes are in Recently Deleted, which deleting it deletes too.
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

/// What a notebook dialog did with an event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotebookDialogResponse {
    /// What the kit's dialog did.
    pub dialog: DialogResponse,
    /// What the person answered, after which its user closes it.
    pub answer: Option<NotebookDialogAnswer>,
}

/// The dialogs the notebook switcher's menu opens.
///
/// New Notebook… and Rename Notebook… ask for a name and say why one is not allowed, and Delete Notebook… names the
/// notebook and how many notes it holds, counting those in its Recently Deleted, and says they are deleted for good. A name is checked against every other
/// notebook's, by `notebook-model`'s rule.
#[derive(Clone, Debug, PartialEq)]
pub struct NotebookDialog {
    kind: NotebookDialogKind,
    dialog: Dialog,
    other_names: Vec<String>,
}

impl NotebookDialog {
    /// Shows the dialog `scene` says at `time`.
    #[must_use]
    pub fn show(scene: NotebookDialogScene<'_>, theme: Theme, time: HostTime) -> Self {
        let NotebookDialogScene {
            kind,
            notebooks:
                LibraryNotebooks {
                    all: notebooks,
                    current,
                },
            deleted_note_count,
        } = scene;
        let current_summary = notebooks
            .iter()
            .find(|notebook| Some(notebook.id) == current);
        let current_name = current_summary.map_or("", |notebook| notebook.name.as_str());
        let other_names = notebooks
            .iter()
            .filter(|notebook| kind == NotebookDialogKind::New || Some(notebook.id) != current)
            .map(|notebook| notebook.name.clone())
            .collect();
        let name_field = |text: &str| DialogBody::TextField {
            text: text.to_owned(),
            placeholder: "Name".to_owned(),
            label: "Name".to_owned(),
        };
        let content = match kind {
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
            NotebookDialogKind::Rename => DialogContent {
                id: NOTEBOOK_DIALOG,
                title: "Rename Notebook".to_owned(),
                message: None,
                body: name_field(current_name),
                buttons: vec![
                    button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                    button(CONFIRM, "Rename", DialogButtonKind::Default),
                ],
            },
            NotebookDialogKind::Delete => DialogContent {
                id: NOTEBOOK_DIALOG,
                title: format!("Delete “{current_name}”?"),
                message: Some(deleted_for_good(
                    current_summary.map_or(0, |notebook| notebook.note_count) + deleted_note_count,
                )),
                body: DialogBody::Nothing,
                buttons: vec![
                    button(CANCEL, "Cancel", DialogButtonKind::Cancel),
                    button(CONFIRM, "Delete", DialogButtonKind::Destructive),
                ],
            },
        };
        let mut shown = Self {
            kind,
            dialog: Dialog::show(content, theme, time),
            other_names,
        };
        shown.check_name();
        shown
    }

    /// Which dialog it is.
    #[must_use]
    pub const fn kind(&self) -> NotebookDialogKind {
        self.kind
    }

    /// The kit's dialog, to place, draw, describe and type into.
    #[must_use]
    pub const fn dialog(&self) -> &Dialog {
        &self.dialog
    }

    /// The kit's dialog, to place, close and type into.
    pub const fn dialog_mut(&mut self) -> &mut Dialog {
        &mut self.dialog
    }

    /// Says what is wrong with the name typed, once it was changed or Return was pressed, and whether it can be
    /// accepted. Its user calls it after the field's text input document was written to.
    pub fn check_name(&mut self) {
        if self.kind == NotebookDialogKind::Delete {
            return;
        }
        let Some(typed) = self.dialog.text() else {
            return;
        };
        let checked = notebook_name(typed, self.other_names.iter().map(String::as_str));
        self.dialog.set_accepts(checked.is_ok());
        let problem = checked.err().map(|problem| problem_words(&problem));
        let shown = problem.filter(|_| self.dialog.is_touched());
        self.dialog.set_problem(shown);
    }

    /// Takes an event while it is open, which is offered every event first, and turns a press of one of its buttons
    /// into the answer.
    pub fn handle_event(&mut self, event: &HostEvent, host: FieldHost) -> NotebookDialogResponse {
        self.check_name();
        let dialog = self.dialog.handle_event(event, host);
        self.check_name();
        let answer = dialog.pressed.and_then(|pressed| self.answer(pressed));
        NotebookDialogResponse { dialog, answer }
    }

    fn answer(&self, pressed: u32) -> Option<NotebookDialogAnswer> {
        if pressed == CANCEL {
            return Some(NotebookDialogAnswer::Cancel);
        }
        if self.kind == NotebookDialogKind::Delete {
            return Some(NotebookDialogAnswer::Delete);
        }
        let typed = self.dialog.text()?;
        let name = notebook_name(typed, self.other_names.iter().map(String::as_str)).ok()?;
        Some(match self.kind {
            NotebookDialogKind::New => NotebookDialogAnswer::Make(name),
            NotebookDialogKind::Rename | NotebookDialogKind::Delete => {
                NotebookDialogAnswer::Rename(name)
            }
        })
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

fn problem_words(problem: &NotebookNameProblem) -> String {
    match problem {
        NotebookNameProblem::Empty => "A notebook needs a name.".to_owned(),
        NotebookNameProblem::Taken(other) => {
            format!("There is already a notebook named “{other}”.")
        }
    }
}
