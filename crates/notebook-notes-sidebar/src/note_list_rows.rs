use notebook_editor::SearchHitPlace;
use notebook_model::{DeletedNote, NoteId, NoteSummary};

/// One row the note list shows while it is searched, as the search found it: a note of the notebook that holds the
/// words, with its note preview as it was when found and what its row shows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundNote {
    /// The note.
    pub note: NoteId,
    /// Its note preview, or `None` for a blank note.
    pub preview: Option<String>,
    /// The words of the note around the match.
    pub snippet: String,
    /// The match a press on the row opens.
    pub opens: SearchHitPlace,
}

/// What the search shows in the note list: the rows of the notes found, in the note order, or `None` while nothing is
/// searched.
///
/// The search is a worker value holding this, so that while it is pending the list keeps the rows it last showed.
pub type NotesFound = Option<Vec<FoundNote>>;

/// One row of the note list while it is searched: a note that holds the words, with what its row shows under its note
/// preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchRow {
    /// Where the note is among the notebook's notes in order.
    pub note: usize,
    /// The words of the note around the match.
    pub snippet: String,
    /// The match a press on the row opens.
    pub opens: SearchHitPlace,
}

/// The notes the note list has a row for.
///
/// They are the notebook's, in the note order, its notes in Recently Deleted, the one deleted longest ago first, or
/// the search hits among the notebook's notes, in the note order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteListRows<'a> {
    /// The notebook's notes.
    Notes(&'a [NoteSummary]),
    /// Its notes in Recently Deleted.
    Deleted(&'a [DeletedNote]),
    /// The search hits among `notes`, the notebook's notes, each over the words around its match.
    Searched {
        /// The notebook's notes in order.
        notes: &'a [NoteSummary],
        /// The rows, in the notes' order.
        rows: &'a [SearchRow],
    },
}

impl NoteListRows<'_> {
    /// How many rows there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.len(),
            Self::Deleted(deleted) => deleted.len(),
            Self::Searched { rows, .. } => rows.len(),
        }
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn summary(&self, row: usize) -> Option<&NoteSummary> {
        match self {
            Self::Notes(notes) => notes.get(row),
            Self::Deleted(deleted) => deleted.get(row).map(|deleted| &deleted.summary),
            Self::Searched { notes, rows } => notes.get(rows.get(row)?.note),
        }
    }

    pub(crate) fn snippet(&self, row: usize) -> Option<&str> {
        match self {
            Self::Searched { rows, .. } => rows.get(row).map(|row| row.snippet.as_str()),
            Self::Notes(_) | Self::Deleted(_) => None,
        }
    }

    pub(crate) fn search_hit_place(&self, row: usize) -> Option<&SearchHitPlace> {
        match self {
            Self::Searched { rows, .. } => rows.get(row).map(|row| &row.opens),
            Self::Notes(_) | Self::Deleted(_) => None,
        }
    }

    pub(crate) fn row_of_note(&self, note: usize) -> Option<usize> {
        match self {
            Self::Notes(_) => Some(note),
            Self::Deleted(_) => None,
            Self::Searched { rows, .. } => rows.iter().position(|row| row.note == note),
        }
    }

    pub(crate) const fn are_deleted(&self) -> bool {
        matches!(self, Self::Deleted(_))
    }
}
