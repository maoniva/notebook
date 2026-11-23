use std::cmp::Ordering;

use crate::id::{NoteId, Time};

const DAY_MILLIS: i64 = 86_400_000;

/// The order of a notebook's notes, earliest first, as the person chooses it: by written, created or modified.
///
/// Every order ends in the note's id, so two notes equal in every date have one order on every device. It is the
/// order the library file's indexes give (`docs/design/storage.md`, "The note order").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteOrder {
    /// By the written day, or for a note with none the day it was created, then the created time.
    #[default]
    Written,
    /// By when the note was created.
    Created,
    /// By when the note was last modified.
    Modified,
}

/// What places a note in each note order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteDates {
    /// The note.
    pub id: NoteId,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when a person set one.
    pub written: Option<i32>,
}

impl NoteDates {
    /// The day that places the note in the written order: its written day, or the day it was created, counted in
    /// UTC as the library file counts it.
    #[must_use]
    pub fn written_or_created_day(&self) -> i64 {
        self.written
            .map_or_else(|| self.created.unix_millis() / DAY_MILLIS, i64::from)
    }
}

impl NoteOrder {
    /// Which of `a` and `b` comes first in this order.
    #[must_use]
    pub fn compare(self, a: &NoteDates, b: &NoteDates) -> Ordering {
        let by_dates = match self {
            Self::Written => a
                .written_or_created_day()
                .cmp(&b.written_or_created_day())
                .then(a.created.cmp(&b.created)),
            Self::Created => a.created.cmp(&b.created),
            Self::Modified => a.modified.cmp(&b.modified),
        };
        by_dates.then(a.id.id().to_bytes().cmp(&b.id.id().to_bytes()))
    }

    /// The number the library file keeps the order as, fixed forever.
    #[must_use]
    pub const fn stored_number(self) -> i64 {
        match self {
            Self::Written => 0,
            Self::Created => 1,
            Self::Modified => 2,
        }
    }

    /// The order the library file keeps as `number`, or `None` for a number no order has.
    #[must_use]
    pub const fn from_stored_number(number: i64) -> Option<Self> {
        match number {
            0 => Some(Self::Written),
            1 => Some(Self::Created),
            2 => Some(Self::Modified),
            _ => None,
        }
    }
}
