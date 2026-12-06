use std::ops::Range;

use crate::{BlockId, NoteDates, NoteId, NotebookId, TextOffset, Time};

/// One note as the launch read gives it: enough to know its note height without reading its blocks, and what its
/// note list row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSummary {
    /// The note.
    pub id: NoteId,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when a person set one.
    pub written: Option<i32>,
    /// How many blocks it holds.
    pub block_count: u64,
    /// The total length in UTF-8 bytes of its block texts.
    pub text_bytes: u64,
    /// How many of its blocks are large headings.
    pub large_heading_count: u64,
    /// How many of its blocks are small headings.
    pub small_heading_count: u64,
    /// Its saved note height in the launch's text layout environment, when one is saved.
    pub height: Option<u32>,
    /// Its note preview, or `None` for a blank note.
    pub preview: Option<String>,
}

impl NoteSummary {
    /// What places it in each note order.
    #[must_use]
    pub const fn dates(&self) -> NoteDates {
        NoteDates {
            id: self.id,
            created: self.created,
            modified: self.modified,
            written: self.written,
        }
    }
}

/// One notebook as the notebook switcher lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotebookSummary {
    /// The notebook.
    pub id: NotebookId,
    /// Its name.
    pub name: String,
    /// How many notes it holds that are not deleted.
    pub note_count: u64,
}

/// A note in Recently Deleted, as the read of a notebook's deleted notes gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletedNote {
    /// The note as a notebook's read gives it, with no saved note height.
    pub summary: NoteSummary,
    /// When it was moved to Recently Deleted.
    pub deleted: Time,
}

/// One note a search found: a note that holds every word typed, in any of its blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    /// The note.
    pub note: NoteId,
    /// The first of its blocks that holds any of the words.
    pub block: BlockId,
    /// That block's text.
    pub text: String,
    /// How many of the note's blocks come before that block.
    pub order: u64,
    /// Its found words, as ranges of that text, in order. Empty when they cannot be told apart from the text.
    pub found_words: Vec<Range<TextOffset>>,
}
