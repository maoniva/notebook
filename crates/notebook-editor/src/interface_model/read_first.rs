use notebook_model::{NoteId, NotebookId, TextPosition, TextSelection};

/// Blocks an action needs that are not loaded, which the app reads before applying it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadFirst {
    /// The blocks the selection is in, which were let go of while the person scrolled away.
    Selection,
    /// A screen of blocks past the loaded ones, when the text position is in the first or last loaded block.
    BlocksBeside(TextPosition),
    /// The first screen of the notebook, in place of the loaded blocks.
    NotebookStart,
    /// The last screen of the notebook, in place of the loaded blocks.
    NotebookEnd,
    /// The whole of a note, in place of the loaded blocks.
    WholeNote(NoteId),
    /// The first screen of a note, in place of the loaded blocks.
    NoteStart(NoteId),
    /// The blocks around a block of a note, in place of the loaded blocks.
    AroundBlock(BlockInNote),
    /// The notebook to open in place of the loaded one, with its notes and a screen of blocks around its viewport
    /// anchor.
    Notebook(NotebookId),
    /// The rest of the notes the selection is in, added to the loaded blocks.
    RestOfNotes(TextSelection),
    /// The notes of the step to undo.
    UndoStep,
    /// The notes of the step to redo.
    RedoStep,
}

/// A block named by its note and its place in the note, as a read around it asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockInNote {
    /// The note.
    pub note: NoteId,
    /// How many of the note's blocks come before it.
    pub order: u64,
}
