use std::ops::Range;

use notebook_editing::{NotePlace, Patch, PutNote};
use notebook_model::{BlockId, NoteBlock, NoteDates, NoteId, NoteOrder, Time};
use notebook_store::{NoteSummary, SavedChoices};

use crate::open_library::{AwaitedAnswer, NotesSinceSent, OpenLibrary};

impl OpenLibrary {
    /// The note order the notes are held in and every read walks.
    #[must_use]
    pub const fn note_order(&self) -> NoteOrder {
        self.note_order
    }

    /// Notes that the person chose `note_order`, to be saved with the next save beside the other choices, and to be
    /// taken by the next [`Self::put_notes_in_order`].
    pub const fn keep_note_order(&mut self, note_order: NoteOrder) {
        self.wanted_note_order = note_order;
        let choices = self.saving.choices_to_keep();
        self.saving.keep_choices(SavedChoices {
            note_order,
            ..choices
        });
    }

    /// Sets the day a person says `note` was written, or clears it with no `day`, at `time`: it changes no block,
    /// is no undo step and keeps the note's modified time. The note is unsaved until a save is answered, after which
    /// [`Self::put_notes_in_order`] moves it under the written order. Says whether the note is held.
    pub fn set_written_day(&mut self, note: NoteId, day: Option<i32>, time: Time) -> bool {
        let Some(summary) = self
            .notebook
            .as_mut()
            .and_then(|notebook| notebook.notes.iter_mut().find(|summary| summary.id == note))
        else {
            return false;
        };
        summary.written = day;
        self.saving.keep_note_dates_change(note, time);
        true
    }

    /// Puts the notes in the chosen note order, as their saved dates place them, and says whether any note moved.
    ///
    /// The loaded blocks stay one run in the new order: of those beside `kept`'s note, only the notes still next to
    /// each other in the new order stay loaded, and a read of more that walked the order before is not taken in.
    /// When `kept` is not loaded, the first loaded block's note stays. Nothing moves while a block or note is
    /// unsaved, since the notes are placed by what is stored.
    pub fn put_notes_in_order(&mut self, kept: Option<BlockId>) -> bool {
        if self.saving.holds_unsaved_content() {
            return false;
        }
        self.note_order = self.wanted_note_order;
        let note_order = self.note_order;
        let Some(notebook) = self.notebook.as_mut() else {
            return false;
        };
        if notebook
            .notes
            .is_sorted_by(|a, b| note_order.compare(&a.dates(), &b.dates()).is_le())
        {
            return false;
        }
        notebook
            .notes
            .sort_by(|a, b| note_order.compare(&a.dates(), &b.dates()));
        self.keep_run_after_notes_moved(kept);
        true
    }

    pub(crate) fn places_in_note_order(&self, patch: &Patch) -> Vec<PutNote> {
        if patch.put_notes.is_empty() {
            return Vec::new();
        }
        let notes = self.notebook.iter().flat_map(|notebook| &notebook.notes);
        let mut held: Vec<NoteDates> = notes
            .filter(|held| !patch.remove_notes.contains(&held.id))
            .map(NoteSummary::dates)
            .collect();
        (patch.put_notes.iter())
            .map(|put_note| {
                let removed = (self.removed_notes.iter()).find(|held| held.id == put_note.note);
                match removed.map(NoteSummary::dates) {
                    Some(dates) if !self.stays_beside_note_modified_too(put_note, patch) => {
                        PutNote {
                            place: self.put_in_order(&mut held, dates),
                            ..*put_note
                        }
                    }
                    _ => *put_note,
                }
            })
            .collect()
    }

    fn put_in_order(&self, held: &mut Vec<NoteDates>, put: NoteDates) -> NotePlace {
        let place = held.partition_point(|held| self.note_order.compare(held, &put).is_lt());
        let before = place.checked_sub(1).map(|before| held[before].id);
        let after = held.get(place).map(|after| after.id);
        held.insert(place, put);
        match (before, after) {
            (Some(before), _) => NotePlace::After(before),
            (None, Some(after)) => NotePlace::Before(after),
            (None, None) => NotePlace::AtEnd,
        }
    }

    fn stays_beside_note_modified_too(&self, put_note: &PutNote, patch: &Patch) -> bool {
        let (NotePlace::After(other) | NotePlace::Before(other)) = put_note.place else {
            return false;
        };
        let is_put = patch.put_notes.iter().any(|put| put.note == other);
        let is_held = (self.notebook.iter())
            .flat_map(|notebook| &notebook.notes)
            .any(|held| held.id == other);
        let is_changed = patch.put.iter().any(|put| put.note == other);
        self.note_order == NoteOrder::Modified && (is_put || (is_held && is_changed))
    }

    pub(crate) fn keep_run_after_notes_moved(&mut self, kept: Option<BlockId>) {
        let kept = kept
            .filter(|kept| NoteBlock::place_in(&self.loaded_blocks, *kept).is_some())
            .or_else(|| self.loaded_blocks.first().map(|first| first.block.id()));
        if let Some(kept) = kept {
            self.keep_run_beside(kept);
        }
        self.awaited
            .retain(|(_, awaited)| !matches!(awaited, AwaitedAnswer::Blocks(_)));
        for (_, awaited) in &mut self.awaited {
            if let AwaitedAnswer::Around(_, notes_since) = awaited {
                *notes_since = NotesSinceSent::Moved;
            }
        }
    }

    pub(crate) fn keep_run_beside(&mut self, kept: BlockId) {
        let notes = self
            .notebook
            .as_ref()
            .map_or(&[][..], |notebook| notebook.notes.as_slice());
        let Some(kept_range) = run_in_order_beside(&self.loaded_blocks, kept, notes) else {
            return;
        };
        let note_place = |note: NoteId| notes.iter().position(|summary| summary.id == note);
        let first_note = self.loaded_blocks[kept_range.start].note;
        let last_note = self.loaded_blocks[kept_range.end - 1].note;
        let start_loaded = kept_range.start > 0 || self.reaches_start;
        let end_loaded = kept_range.end < self.loaded_blocks.len() || self.reaches_end;
        self.reaches_start = start_loaded && note_place(first_note) == Some(0);
        self.reaches_end =
            end_loaded && note_place(last_note) == Some(notes.len().saturating_sub(1));
        self.loaded_blocks.truncate(kept_range.end);
        for let_go in self.loaded_blocks.drain(..kept_range.start) {
            self.list_numbering_before_loaded
                .number(let_go.note, &let_go.block);
        }
    }
}

fn run_in_order_beside(
    blocks: &[NoteBlock],
    kept: BlockId,
    notes: &[NoteSummary],
) -> Option<Range<usize>> {
    let groups: Vec<Range<usize>> = blocks
        .chunk_by(|ahead, behind| ahead.note == behind.note)
        .scan(0, |start, group| {
            let range = *start..*start + group.len();
            *start = range.end;
            Some(range)
        })
        .collect();
    let place = NoteBlock::place_in(blocks, kept)?;
    let kept_group = groups.iter().position(|group| group.contains(&place))?;
    let note_place = |group: &Range<usize>| {
        notes
            .iter()
            .position(|summary| summary.id == blocks[group.start].note)
    };
    let next_to = |before: &Range<usize>, after: &Range<usize>| matches!((note_place(before), note_place(after)), (Some(a), Some(b)) if a + 1 == b);
    let mut first = kept_group;
    while first > 0 && next_to(&groups[first - 1], &groups[first]) {
        first -= 1;
    }
    let mut last = kept_group;
    while last + 1 < groups.len() && next_to(&groups[last], &groups[last + 1]) {
        last += 1;
    }
    Some(groups[first].start..groups[last].end)
}
