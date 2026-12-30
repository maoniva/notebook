use std::ops::Range;

use host_contract::ClipboardContent;
use notebook_model::{BlockId, Fragment, NoteId, TextOffset, TextPosition, TextSelection};

use crate::actions::NotebookEnd;

/// What an applied action asks of the host or of the notebook view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Move the viewport as little as it must to show the text position, above an on-screen keyboard.
    Reveal(TextPosition),
    /// Jump the viewport to the start or the end of the notebook.
    JumpToNotebookEnd(NotebookEnd),
    /// Jump the viewport so that as much of the note as fits shows between what the platform covers at its top and
    /// at its foot, with as much of the note's top margin as that leaves room for, and at least one line
    /// of it.
    JumpToNoteView(NoteId),
    /// Write the content to the clipboard, and for a cut, delete `cut` once it is written.
    WriteClipboard {
        /// What to write.
        content: ClipboardContent,
        /// The selection a cut deletes.
        cut: Option<TextSelection>,
    },
    /// Read the clipboard, to paste what it holds in this style.
    ReadClipboard(PasteStyle),
    /// Show the platform's edit menu.
    ShowEditMenu,
    /// Tell the platform the composition ended, when the app ended it.
    EndPlatformComposing,
    /// Tell the platform's text input that the selection changed, or the text and the selection.
    TellTextInput(TextInputChange),
    /// Tell the platform's text input, once it has finished the typing it is making, that the text and the
    /// selection are not what the typing left: the app changed them further, as when a typed list marker starts a list,
    /// or refused the typing, as over a note date selected alone.
    TellTextInputAfterTyping,
    /// Raise the platform's on-screen keyboard, so that the person can type at the caret at once.
    RaiseKeyboard,
    /// Give the keyboard's focus to the notes sidebar's search field.
    FocusSearchField,
    /// Give the keyboard's focus to the notebook view.
    FocusNotebookView,
    /// Jump the viewport so that the block's top sits a third of the way down it, and mark the found word there until
    /// the search text changes.
    ShowSearchHit {
        /// The block the found word is in.
        block: BlockId,
        /// The found word, in the block's text.
        found_word: Range<TextOffset>,
    },
}

/// The kinds and formats a paste takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteStyle {
    /// Those it was copied with.
    Copied,
    /// The formats at the caret, with each line a body block.
    AtTheCaret,
}

/// What the clipboard held for a paste, read as its [`PasteStyle`] asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pasted {
    /// A fragment with its own kinds and formats, for [`PasteStyle::Copied`].
    Fragment(Fragment),
    /// Plain text that takes the formats at the caret, for [`PasteStyle::AtTheCaret`].
    Text(String),
}

/// What changed that the platform's text input is told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputChange {
    /// The selection, and not the text.
    Selection,
    /// The text, and with it the selection.
    TextAndSelection,
}
