//! Edits, planned into a patch and its inverse, undo steps, and fragments for the clipboard.
//!
//! An [`Edit`] is one change to a notebook's content, stated as data. [`plan_edit`] is the pure function that turns
//! an edit, the loaded blocks and the selection before it into a [`PlannedEdit`]: the [`Patch`] that makes the
//! change, with the selection afterwards, and the patch that reverses it, with the selection from before. The same
//! edit on the same blocks always gives the same patches, since every id an edit needs is in the edit itself.
//!
//! No edit changes the indent of a block it does not name, other than the child blocks that move with a list item.
//! The list item rule limits only indenting a list item and dropping one after a list drag: neither puts it more
//! than one deeper than the block before it, or above 0 when it is the first block of its note. [`apply_patch`]
//! applies a patch to blocks: `notebook-library` applies it to the loaded blocks with it, and planning a paste over
//! a selection applies its deletion to a copy of them.
//!
//! [`lift_list_item`] finds a list item with its child blocks and the list it can be dropped in, as a list drag
//! lifts it, and gives the [`Edit::MoveListItem`] that drops it.
//!
//! [`UndoSteps`] records each planned edit as an [`UndoStep`], joining a burst of typing or of
//! deleting into one, and gives the patch that Undo or Redo applies.
//!
//! Cut, copy and paste carry fragments: [`lift_fragment`] lifts one out of a selection, [`FragmentPut`] puts one in
//! place of a selection, and [`fragment_bytes`] and [`fragment_from_bytes`] turn one into the bytes of the app's own
//! clipboard format, [`FRAGMENT_FORMAT`], and back. [`lift_fragment_with_plain_text`] also writes the plain text beside
//! them, with each numbered item's number as drawn, and [`fragment_from_plain_text`] reads plain text from other apps,
//! or [`fragment_of_lines_in_formats`] where the text is to match what is around it. [`lift_markdown`] writes a
//! selection as Markdown.

mod across;
mod adding_notes;
mod applying;
mod copied_note_dates;
mod edit;
mod formatting;
mod fragment_bytes;
mod fragments;
mod indents;
mod kinds;
mod list_items;
mod markdown;
mod markdown_escapes;
mod markdown_marks;
mod markdown_text;
mod moving;
mod note_blocks;
mod plain_text;
mod plan;
mod spans;
mod step_joining;
mod steps_let_go;
mod undo_step;
mod undo_steps;
mod written_text;

pub use applying::apply_patch;
pub use copied_note_dates::CopiedNoteDate;
pub use edit::{
    Edit, FragmentPut, IndentStep, Landing, LoadedRun, MoveDirection, NotePlace, Patch,
    PlannedEdit, PutNote, Refusal,
};
pub use fragment_bytes::{
    FRAGMENT_FORMAT, FragmentBytesError, TEXT_WITHOUT_NOTE_DATES_FORMAT, fragment_bytes,
    fragment_from_bytes,
};
pub use fragments::{
    lift_fragment, lift_fragment_with_plain_text, lift_markdown, selection_in_order,
};
pub use list_items::{LiftedListItem, lift_list_item};
pub use plain_text::{
    fragment_from_plain_text, fragment_of_lines_in_formats, kind_of_typed_list_marker,
};
pub use plan::{block_with_text_replaced, plan_edit};
pub use step_joining::StepJoining;
pub use undo_step::{
    NoteDeletion, SelectionWithItsNotes, SelectionsOfDeletion, UndoOrRedo, UndoStep,
};
pub use undo_steps::{NotesGoneOrCome, UndoSteps, WrittenBlock};
