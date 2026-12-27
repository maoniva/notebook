use notebook_editing::{LoadedRun, Patch};
use notebook_model::{BlockId, ListNumbering, NoteId, TextSelection};
use notebook_settings::Settings;

use super::ReadFirst;
use crate::caret_movement::CaretBlock;

/// What applying an action reads, and the ids it is given for what it makes.
pub trait LoadedNotebook {
    /// The loaded blocks, in notebook order, with whether they reach either end of the notebook.
    fn run(&self) -> LoadedRun<'_>;
    /// The list numbering in force before the first block of [`Self::run`], counted from the blocks above it.
    fn list_numbering_before_run(&self) -> ListNumbering;
    /// The loaded blocks that are laid out, as moving the caret sees them.
    fn caret_blocks(&self) -> Vec<CaretBlock<'_>>;
    /// The notebook's notes in order, each with its block count.
    fn notes(&self) -> &[NoteBlockCount];
    /// Whether `note` is a blank note made since the library was opened that never held anything but whitespace.
    fn note_is_untouched(&self, note: NoteId) -> bool;
    /// Whether `note` goes when the person leaves it: it is untouched, and no edit changed it together with another.
    fn note_goes_when_left(&self, note: NoteId) -> bool;
    /// The patch Undo would apply, or why there is none.
    fn step_to_undo(&self) -> StepPatch<'_>;
    /// The patch Redo would apply, or why there is none.
    fn step_to_redo(&self) -> StepPatch<'_>;
    /// The reads already made for the action being applied.
    fn reads_made(&self) -> &[ReadFirst];
    /// The settings the open library holds, once it holds them.
    fn settings(&self) -> Option<&Settings>;
    /// The words of the note date shown above `note`, or `None` when none shows.
    fn note_date_words(&self, note: NoteId) -> Option<String>;
    /// An id for a block the action makes.
    fn new_block_id(&mut self) -> BlockId;
    /// An id for a note the action makes.
    fn new_note_id(&mut self) -> NoteId;
}

/// A note of the notebook, with how many blocks it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteBlockCount {
    /// The note.
    pub note: NoteId,
    /// How many blocks it holds, loaded or not.
    pub block_count: u64,
}

/// The patch an undo or a redo would apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepPatch<'a> {
    /// There is no step.
    NoStep,
    /// There is a step, but the blocks it changes are not loaded.
    NotLoaded,
    /// The patch, ready to apply.
    Ready(&'a Patch),
    /// The step is the deletion of a note, which changes no block: Undo brings the note back and Redo deletes it
    /// again, with this selection afterwards.
    NoteDeletion(TextSelection),
}
