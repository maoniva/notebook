use interface_kit::{
    DialogAnswer, DialogBody, DialogButton, DialogButtonKind, DialogContent, DialogEvents, View,
    dialog_checking,
};
use notebook_model::{NoteId, NotebookId, notebook_name};
use reactive_values::{Derived, Readable, derived};

use crate::note_list::{NoteListLook, row_key};

use crate::dialog_buttons::{CANCEL, CONFIRM};
use crate::note_dialogs::{NOTE_DIALOG, NoteDialogAsks};
use crate::notebook_dialogs::{
    NotebookDialogAnswer, NotebookDialogKind, NotebookDialogScene, notebook_dialog_content,
    problem_words,
};

/// What a dialog of the notes sidebar opens from.
///
/// The dialog is the overlay of that control, and one a row's menu opened is the overlay of the row, so a control's own
/// [`NotesSidebarDialogProps::opener`] is never [`Self::RowMenu`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSidebarDialogOpener {
    /// The notebook switcher, whose menu asks to make, rename or delete a notebook.
    NotebookSwitcher,
    /// The note list filter button, whose menu asks to delete every note in Recently Deleted.
    NoteListFilter,
    /// The note list row of this key, whose action or swipe asks to delete its note.
    Row(u64),
    /// The menu of the note list row of this key, over which the dialog lies as it does for [`Self::Row`].
    RowMenu(u64),
}

impl NotesSidebarDialogOpener {
    fn lies_over(self, control: Self) -> bool {
        match self {
            Self::RowMenu(row) => control == Self::Row(row),
            _ => control == self,
        }
    }
}

/// What a dialog of the notes sidebar asks: about a notebook, checking a name against the other notebooks' names, or
/// before a note is deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotesSidebarDialogAsks {
    /// A dialog of the notebook switcher's.
    Notebook {
        /// Which one.
        kind: NotebookDialogKind,
        /// The notebook it renames or deletes, or `None` when it makes one.
        notebook: Option<NotebookId>,
        /// The names a name typed is checked against.
        other_names: Vec<String>,
    },
    /// A dialog that asks before a note is deleted.
    Note(NoteDialogAsks),
}

/// What a person answered in a dialog of the notes sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotesSidebarDialogAnswer {
    /// The answer of a notebook dialog.
    Notebook(NotebookDialogAnswer),
    /// What a note dialog confirmed, or `None` once it was cancelled.
    Note(Option<NoteDialogAsks>),
}

/// A dialog open on one of the notes sidebar's controls: which one, what it shows and what it asks.
///
/// New Notebook… and Rename Notebook… ask for a name and say why one is not allowed, by `notebook-model`'s rule;
/// Delete Notebook… names the notebook and how many notes it holds, counting those in its Recently Deleted. A note
/// dialog names what it deletes, says whether it can be brought back, and starts with the focus on Cancel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotesSidebarDialog {
    /// The control it opened from.
    pub opener: NotesSidebarDialogOpener,
    /// What it shows.
    pub content: DialogContent,
    /// What it asks.
    pub asks: NotesSidebarDialogAsks,
}

impl NotesSidebarDialog {
    /// The notebook dialog `scene` says, opened from the notebook switcher.
    #[must_use]
    pub fn notebook(scene: NotebookDialogScene<'_>) -> Self {
        let kind = scene.kind;
        let other_names = (scene.notebooks.all.iter())
            .filter(|notebook| {
                kind == NotebookDialogKind::New || Some(notebook.id) != scene.notebooks.current
            })
            .map(|notebook| notebook.name.clone())
            .collect();
        Self {
            opener: NotesSidebarDialogOpener::NotebookSwitcher,
            content: notebook_dialog_content(scene),
            asks: NotesSidebarDialogAsks::Notebook {
                kind,
                notebook: (scene.notebooks.current).filter(|_| kind != NotebookDialogKind::New),
                other_names,
            },
        }
    }

    /// The note dialog that asks `asks`, opened from the row of the note it deletes, or from the note list filter
    /// button for Delete All.
    #[must_use]
    pub fn note(asks: NoteDialogAsks) -> Self {
        Self::note_opened_from(asks, NotesSidebarDialogOpener::Row)
    }

    /// The note dialog that asks `asks`, opened by an item of the menu of the note's row, which keeps the outline it had
    /// under the menu.
    #[must_use]
    pub fn note_from_row_menu(asks: NoteDialogAsks) -> Self {
        Self::note_opened_from(asks, NotesSidebarDialogOpener::RowMenu)
    }

    fn note_opened_from(
        asks: NoteDialogAsks,
        opener_of_row: fn(u64) -> NotesSidebarDialogOpener,
    ) -> Self {
        let opener = match asks {
            NoteDialogAsks::Delete { note, .. }
            | NoteDialogAsks::DeletePermanently { note, .. } => opener_of_row(row_key(note)),
            NoteDialogAsks::DeleteAll { .. } => NotesSidebarDialogOpener::NoteListFilter,
        };
        Self {
            opener,
            content: note_dialog_content(&asks),
            asks: NotesSidebarDialogAsks::Note(asks),
        }
    }

    pub(crate) const fn row_of_menu_that_opened_it(&self) -> Option<u64> {
        match self.opener {
            NotesSidebarDialogOpener::RowMenu(row) => Some(row),
            _ => None,
        }
    }

    /// The note it asks to delete, for a dialog that asks before one note is deleted.
    #[must_use]
    pub const fn deletes_note(&self) -> Option<NoteId> {
        match &self.asks {
            NotesSidebarDialogAsks::Note(
                NoteDialogAsks::Delete { note, .. }
                | NoteDialogAsks::DeletePermanently { note, .. },
            ) => Some(*note),
            _ => None,
        }
    }

    /// The notebook it asks about as a whole: the one to rename or delete, or whose Recently Deleted to empty.
    #[must_use]
    pub const fn asks_about_notebook(&self) -> Option<NotebookId> {
        match &self.asks {
            NotesSidebarDialogAsks::Notebook { notebook, .. } => *notebook,
            NotesSidebarDialogAsks::Note(NoteDialogAsks::DeleteAll { notebook }) => Some(*notebook),
            NotesSidebarDialogAsks::Note(_) => None,
        }
    }

    /// What the button pressed in it answers, with the name typed, or nothing for a name that is not allowed.
    #[must_use]
    pub fn answer_of(&self, answer: &DialogAnswer) -> Option<NotesSidebarDialogAnswer> {
        let confirmed = answer.button == CONFIRM;
        Some(match &self.asks {
            NotesSidebarDialogAsks::Note(asks) => {
                NotesSidebarDialogAnswer::Note(confirmed.then(|| asks.clone()))
            }
            NotesSidebarDialogAsks::Notebook { .. } if !confirmed => {
                NotesSidebarDialogAnswer::Notebook(NotebookDialogAnswer::Cancel)
            }
            NotesSidebarDialogAsks::Notebook {
                kind: NotebookDialogKind::Delete,
                ..
            } => NotesSidebarDialogAnswer::Notebook(NotebookDialogAnswer::Delete),
            NotesSidebarDialogAsks::Notebook {
                kind, other_names, ..
            } => {
                let typed = answer.text.as_deref()?;
                let name = notebook_name(typed, other_names.iter().map(String::as_str)).ok()?;
                NotesSidebarDialogAnswer::Notebook(if *kind == NotebookDialogKind::New {
                    NotebookDialogAnswer::Make(name)
                } else {
                    NotebookDialogAnswer::Rename(name)
                })
            }
        })
    }
}

/// What a dialog of the notes sidebar's controls is given: the dialog open, the control it is the overlay of, and the
/// action of its answer.
#[derive(Debug)]
pub struct NotesSidebarDialogProps<A> {
    /// How the note list shows, which holds the dialog open on one of the sidebar's controls.
    pub look: Derived<NoteListLook>,
    /// The control this overlay belongs to.
    pub opener: NotesSidebarDialogOpener,
    /// The action of a button pressed.
    pub answered: fn(DialogAnswer) -> A,
}

impl<A> Clone for NotesSidebarDialogProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NotesSidebarDialogProps<A> {}

impl<A: 'static> NotesSidebarDialogProps<A> {
    /// Whether the dialog of this overlay's control is open.
    #[must_use]
    pub fn is_open(self) -> reactive_values::Derived<bool> {
        let (look, opener) = (self.look, self.opener);
        derived("notes sidebar dialog open", move || {
            look.with(|look| {
                (look.dialog.as_ref()).is_some_and(|dialog| dialog.opener.lies_over(opener))
            })
        })
    }
}

/// The dialog of one of the notes sidebar's controls, as the kit's dialog view, an overlay of that control.
#[must_use]
pub fn notes_sidebar_dialog<A: 'static>(props: NotesSidebarDialogProps<A>) -> View<A> {
    let (look, opener) = (props.look, props.opener);
    let open = derived("notes sidebar dialog", move || {
        look.with(|look| {
            look.dialog
                .clone()
                .filter(|open| open.opener.lies_over(opener))
        })
    });
    let shown = derived("notes sidebar dialog shown", move || {
        open.with(|open| open.as_ref().map(|open| open.content.clone()))
    });
    let content = derived("notes sidebar dialog content", move || {
        shown.get().unwrap_or_else(DialogContent::empty)
    });
    let taken = derived("notes sidebar dialog taken names", move || {
        open.with(|open| match open.as_ref().map(|open| &open.asks) {
            Some(NotesSidebarDialogAsks::Notebook { other_names, .. }) => {
                TakenNames(other_names.clone())
            }
            _ => TakenNames(Vec::new()),
        })
    });
    dialog_checking(
        content,
        taken,
        name_problem,
        DialogEvents {
            answered: props.answered,
        },
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TakenNames(Vec<String>);

fn name_problem(taken: &TakenNames, typed: &str) -> Option<String> {
    notebook_name(typed, taken.0.iter().map(String::as_str))
        .err()
        .map(|problem| problem_words(&problem))
}

const BLANK_NOTE: &str = "New Note";

/// What the dialog that asks `asks` before a note is deleted shows: what it deletes, whether it can be brought back,
/// and its Cancel and destructive buttons.
#[must_use]
pub fn note_dialog_content(asks: &NoteDialogAsks) -> DialogContent {
    let named = |preview: &Option<String>| preview.as_deref().unwrap_or(BLANK_NOTE).to_owned();
    let (title, message, confirm) = match asks {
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
        NoteDialogAsks::DeleteAll { .. } => (
            "Permanently Delete All?".to_owned(),
            "This cannot be undone.",
            "Delete All",
        ),
    };
    DialogContent {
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
    }
}
