use notebook_editing::{PlannedEdit, StepJoining};
use notebook_model::NoteId;
use notebook_settings::SettingChange;

use super::{Ask, InterfaceModel};

/// What applying an action gives back.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Applied {
    /// Whether the action applies here at all, so that a key that named it is not passed on.
    pub taken: bool,
    /// The changes to the content, in order.
    pub changes: Vec<ContentChange>,
    /// The changes to the settings, in order, for the app to make on the open library at the time of the action.
    pub setting_changes: Vec<SettingChange>,
    /// What to ask of the host and of the notebook view, in order.
    pub asks: Vec<Ask>,
}

impl Applied {
    /// Whether anything came of the action for the person, which took the model from `before` to `after`: a change to
    /// the content, something asked for, another selection or composing text, or a format set for what is typed next.
    /// Telling the platform's text input that typing was refused is nothing, and so is reading the clipboard, since the
    /// paste that arrives says whether there was anything to put in.
    #[must_use]
    pub fn did_something(&self, before: &InterfaceModel, after: &InterfaceModel) -> bool {
        let counts_as_something_done =
            |ask: &Ask| !matches!(ask, Ask::TellTextInputAfterTyping | Ask::ReadClipboard(_));
        !self.changes.is_empty()
            || self.asks.iter().any(counts_as_something_done)
            || after.selection() != before.selection()
            || after.composition != before.composition
            || (after.typing_format.is_some() && after.typing_format != before.typing_format)
    }
}

/// A change to the content an applied action makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentChange {
    /// Apply the planned edit and record it as an undo step, joined to the open one as `joining` allows.
    Edit {
        /// The edit.
        planned: PlannedEdit,
        /// How it joins the open undo step.
        joining: StepJoining,
    },
    /// Apply the planned edit, which removes an untouched blank note for good, without recording an undo step, and
    /// let go of the undo steps that can no longer be made.
    RemoveUntouchedNote(PlannedEdit),
    /// End the open undo step.
    EndUndoStep,
    /// Join the latest undo step to the one before it.
    JoinLatestUndoSteps,
    /// Apply the patch that [`LoadedNotebook::step_to_undo`] gave.
    Undo,
    /// Apply the patch that [`LoadedNotebook::step_to_redo`] gave.
    Redo,
    /// Set or clear the note's written day, with no undo step, changing no block and keeping its modified time.
    SetWrittenDay {
        /// The note.
        note: NoteId,
        /// The written day, as days since the Unix epoch, or `None` to clear it.
        day: Option<i32>,
    },
}
