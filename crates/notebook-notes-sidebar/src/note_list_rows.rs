use notebook_editor::SearchHitPlace;
use std::collections::HashSet;

use notebook_model::{DeletedNote, NoteId, NoteSummary};

use crate::note_list::row_key;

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

/// The notes of `found` that are no longer among `notes`, the notebook's notes, such as a note deleted while the
/// search for it was still out, which the note list leaves out of the rows found.
#[must_use]
pub fn found_gone(found: &[FoundNote], notes: &[NoteSummary]) -> Vec<NoteId> {
    let mut gone: HashSet<NoteId> = found.iter().map(|found| found.note).collect();
    for note in notes {
        if gone.is_empty() {
            break;
        }
        gone.remove(&note.id);
    }
    found
        .iter()
        .map(|found| found.note)
        .filter(|note| gone.contains(note))
        .collect()
}

/// The notes the note list has a row for.
///
/// They are the notebook's, its notes in Recently Deleted, or the search hits among the notebook's notes, each in the
/// note order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteListRows<'a> {
    /// The notebook's notes.
    Notes(&'a [NoteSummary]),
    /// Its notes in Recently Deleted.
    Deleted(&'a [DeletedNote]),
    /// The notes the search found among `notes`, the notebook's notes, each over the words around its match, but
    /// those `gone`.
    Searched {
        /// The notebook's notes in order.
        notes: &'a [NoteSummary],
        /// The notes found, in the notes' order, as the search's worker value holds them.
        found: &'a [FoundNote],
        /// The notes found that are no longer among `notes`.
        gone: &'a [NoteId],
    },
}

impl NoteListRows<'_> {
    /// How many rows there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.len(),
            Self::Deleted(deleted) => deleted.len(),
            Self::Searched { found, gone, .. } => found.len() - gone.len(),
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
            Self::Searched { notes, .. } => {
                let found = self.found_shown().nth(row)?;
                notes.iter().find(|note| note.id == found.note)
            }
        }
    }

    pub(crate) fn row_with_key(&self, key: u64) -> Option<(usize, NoteId)> {
        let row = match self {
            Self::Notes(notes) => notes.iter().position(|note| row_key(note.id) == key),
            Self::Deleted(deleted) => deleted
                .iter()
                .position(|deleted| row_key(deleted.summary.id) == key),
            Self::Searched { .. } => self
                .found_shown()
                .position(|found| row_key(found.note) == key),
        }?;
        Some((row, self.summary(row)?.id))
    }

    pub(crate) fn search_hit_place(&self, row: usize) -> Option<&SearchHitPlace> {
        self.found_shown().nth(row).map(|found| &found.opens)
    }

    pub(crate) fn found_shown(&self) -> impl Iterator<Item = &FoundNote> {
        let (found, gone): (&[FoundNote], &[NoteId]) = match self {
            Self::Searched { found, gone, .. } => (found, gone),
            Self::Notes(_) | Self::Deleted(_) => (&[], &[]),
        };
        found
            .iter()
            .filter(move |found| !gone.contains(&found.note))
    }

    pub(crate) const fn is_searched(&self) -> bool {
        matches!(self, Self::Searched { .. })
    }

    pub(crate) const fn are_deleted(&self) -> bool {
        matches!(self, Self::Deleted(_))
    }
}
