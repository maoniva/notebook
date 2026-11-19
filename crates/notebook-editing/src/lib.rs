//! Edits, planned into a patch and its inverse, undo steps, and fragments for the clipboard.
//!
//! An [`Edit`] is one change to a notebook's content, stated as data. [`plan_edit`] is the pure function that turns
//! an edit, the loaded blocks and the selection before it into a [`PlannedEdit`]: the [`Patch`] that makes the
//! change, with the selection afterwards, and the patch that reverses it, with the selection from before. The same
//! edit on the same blocks always gives the same patches, since every id an edit needs is in the edit itself.
//!
//! Every patch leaves each note keeping the rule that a list item is at most one deeper than the block before it,
//! and at 0 when it is the first block of its note: an edit that would break it lowers the indent of the list items
//! that would, as part of its own patch. Applying a patch is `notebook-library`'s.
//!
//! [`lift_list_item`] finds a list item with its child blocks and the list it can be dropped in, as a list drag
//! lifts it, and gives the [`Edit::MoveListItem`] that drops it.
//!
//! [`UndoSteps`] records each planned edit as an [`UndoStep`], joining a burst of typing into one, and gives the
//! patch that Undo or Redo applies.

mod across;
mod adding_notes;
mod edit;
mod formatting;
mod indents;
mod kinds;
mod list_items;
mod moving;
mod note_blocks;
mod plan;
mod spans;
mod undo_steps;

pub use edit::{
    Edit, IndentStep, Landing, LoadedRun, MoveDirection, NotePlace, Patch, PlannedEdit, PutNote,
    Refusal,
};
pub use list_items::{LiftedListItem, lift_list_item};
pub use plan::plan_edit;
pub use undo_steps::{StepJoining, UndoStep, UndoSteps};
