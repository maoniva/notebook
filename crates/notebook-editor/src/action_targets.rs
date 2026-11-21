/// Which way a change of the text size steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSizeChange {
    /// To the next larger size.
    Larger,
    /// To the next smaller size.
    Smaller,
    /// To the size the app starts at.
    Default,
}

/// The start or the end of the notebook.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotebookEnd {
    /// The start of the first block of the first note.
    Start,
    /// The end of the last block of the last note.
    End,
}

/// The start or the end of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteEnd {
    /// The start of the note's first block.
    Start,
    /// The end of the note's last block.
    End,
}
