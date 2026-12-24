use std::collections::{HashMap, HashSet};

use notebook_editing::{NotePlace, Patch, PlannedEdit, PutNote, StepJoining, UndoOrRedo, UndoStep};
use notebook_model::{BlockId, NoteBlock, NoteId, Time};
use notebook_store::{Direction, NotePart, NoteSummary};

use crate::OpenLibrary;

const BLOCKS_READ_TO_REACH_A_NOTE_S_END: u32 = 20;

impl OpenLibrary {
    /// Applies a planned edit's patch made at `time`, as [`OpenLibrary::apply`] does, and records the edit as an undo
    /// step, joined to the open one as `joining` allows. `note_before` is the note the head of the selection before
    /// the edit is in, which the step keeps so that the note can be read when the edit is undone. It keeps the note
    /// the head is in after the edit the same way, for when the edit is redone.
    pub fn apply_edit(
        &mut self,
        planned: PlannedEdit,
        joining: StepJoining,
        note_before: Option<NoteId>,
        time: Time,
    ) {
        self.apply(&planned.patch, time);
        let block_before = planned.inverse.selection.head.block;
        let block_after = planned.patch.selection.head.block;
        self.undo_steps.record(planned, joining, time);
        if let Some(note) = note_before {
            self.undo_steps.keep_note_before(block_before, note);
        }
        if let Some(note_after) = self.loaded_note_block(block_after).map(|held| held.note) {
            self.undo_steps.keep_note_after(block_after, note_after);
        }
    }

    /// Applies at `time` the planned edit that removes a blank note the caret left, as [`OpenLibrary::apply`] does,
    /// with no undo step, and lets go of the undo steps that can no longer be made, as
    /// [`UndoSteps::leave_blank_note`] does.
    ///
    /// [`UndoSteps::leave_blank_note`]: notebook_editing::UndoSteps::leave_blank_note
    pub fn remove_blank_note(&mut self, planned: &PlannedEdit, time: Time) {
        self.apply(&planned.patch, time);
        let went_to = self
            .loaded_note_block(planned.patch.selection.head.block)
            .map(|note_block| note_block.note);
        let note_block_counts = self.note_block_counts();
        for &note in &planned.patch.remove_notes {
            self.undo_steps
                .leave_blank_note(note, planned, went_to, &note_block_counts);
        }
    }

    /// Joins the latest undo step to the one before it, as [`UndoSteps::join_latest_two`] does.
    ///
    /// [`UndoSteps::join_latest_two`]: notebook_editing::UndoSteps::join_latest_two
    pub fn join_latest_undo_steps(&mut self) {
        self.undo_steps.join_latest_two();
    }

    /// Ends the open undo step, so the next edit starts a new one.
    pub const fn end_undo_step(&mut self) {
        self.undo_steps.end_step();
    }

    /// The patch Undo applies: the inverse of the latest undo step, with the selection from before it. That of
    /// a note's deletion changes no block, and [`OpenLibrary::undo_note_deletion`] makes it. `None` when
    /// there is no step to undo, or when the blocks it changes are not loaded. [`OpenLibrary::undo`] works out where
    /// the notes it puts back go.
    #[must_use]
    pub fn patch_to_undo(&self) -> Option<&Patch> {
        self.patch_for(UndoOrRedo::Undo)
    }

    /// The patch Redo applies: the latest step undone, with the selection after it. That of a note's deletion changes
    /// no block, and [`OpenLibrary::redo_note_deletion`] makes it. `None` when there is none, or when the blocks it
    /// changes are not loaded. [`OpenLibrary::redo`] works out where the notes it puts back go.
    #[must_use]
    pub fn patch_to_redo(&self) -> Option<&Patch> {
        self.patch_for(UndoOrRedo::Redo)
    }

    /// Whether there is an undo step to undo, loaded or not.
    #[must_use]
    pub fn has_step_to_undo(&self) -> bool {
        self.step_for(UndoOrRedo::Undo).is_some()
    }

    /// Whether there is an undone step to redo, loaded or not.
    #[must_use]
    pub fn has_step_to_redo(&self) -> bool {
        self.step_for(UndoOrRedo::Redo).is_some()
    }

    /// The note the selection Undo puts back is in, when it is known.
    #[must_use]
    pub fn note_selected_by_undo(&self) -> Option<NoteId> {
        self.step_for(UndoOrRedo::Undo)?.note_before
    }

    /// The note the selection Redo puts back is in, when it is known.
    #[must_use]
    pub fn note_selected_by_redo(&self) -> Option<NoteId> {
        self.step_for(UndoOrRedo::Redo)?.note_after
    }

    /// Asks for the whole of the first note in notebook order the step to undo changes, in place of the loaded
    /// blocks, when the blocks it changes are not loaded, and says whether it asked. For a step that removes that
    /// note, or puts a note beside one before it, it asks for the blocks beside its place instead. Once those
    /// blocks are taken in, [`OpenLibrary::read_on_to_undo`] reads the rest of a step that changes several notes, and
    /// the block after the place.
    pub fn read_to_undo(&mut self) -> bool {
        self.read_for(UndoOrRedo::Undo)
    }

    /// Asks for the whole of the first note the step to redo changes, as [`OpenLibrary::read_to_undo`] does.
    pub fn read_to_redo(&mut self) -> bool {
        self.read_for(UndoOrRedo::Redo)
    }

    /// Asks for more blocks after the loaded ones while the step to undo changes notes that are not all loaded, and
    /// says whether it asked. Asked again after each read is taken in, it reads on until the step can be undone or
    /// the loaded blocks reach the end of the notebook.
    pub fn read_on_to_undo(&mut self) -> bool {
        self.read_on_for(UndoOrRedo::Undo)
    }

    /// Asks for more blocks for the step to redo, as [`OpenLibrary::read_on_to_undo`] does.
    pub fn read_on_to_redo(&mut self) -> bool {
        self.read_on_for(UndoOrRedo::Redo)
    }

    /// Applies [`OpenLibrary::patch_to_undo`] at `time`, as an edit made then, and keeps the step for Redo. Does
    /// nothing when that is `None`. A step that deletes a note is undone by [`OpenLibrary::undo_note_deletion`] and not
    /// by this, which changes no note for it. Each note it puts back goes where the note order places it, among the
    /// notes held now and those it puts back with it. In the modified order it goes beside a note the step
    /// changes too, as the step had it, since both are modified by this.
    pub fn undo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_undo().map(|patch| self.placed(patch)) {
            self.apply(&patch, time);
            self.undo_steps.undone();
        }
    }

    /// Applies [`OpenLibrary::patch_to_redo`] at `time`, as an edit made then, and keeps the step for Undo. Does
    /// nothing when that is `None`. A step that deletes a note is made again by [`OpenLibrary::redo_note_deletion`].
    /// Notes it puts back go where [`OpenLibrary::undo`] says.
    pub fn redo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_redo().map(|patch| self.placed(patch)) {
            self.apply(&patch, time);
            self.undo_steps.redone();
        }
    }

    pub(crate) fn step_for(&self, undo_or_redo: UndoOrRedo) -> Option<&UndoStep> {
        match undo_or_redo {
            UndoOrRedo::Undo => self.undo_steps.step_to_undo(),
            UndoOrRedo::Redo => self.undo_steps.step_to_redo(),
        }
    }

    fn patch_for(&self, undo_or_redo: UndoOrRedo) -> Option<&Patch> {
        let step = self.step_for(undo_or_redo)?;
        let applied = step.patch_to(undo_or_redo);
        let present = step.patch_to(undo_or_redo.reversed());
        let loaded = self.loaded_blocks();
        let loaded_ids: HashSet<BlockId> = loaded
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        let loaded_notes: HashSet<NoteId> =
            loaded.iter().map(|note_block| note_block.note).collect();
        let is_loaded = |id| loaded_ids.contains(&id);
        let note_is_loaded = |note| loaded_notes.contains(&note);
        let put_notes = self.places_in_note_order(applied);
        let note_has_place = |note| {
            note_is_loaded(note)
                || put_notes
                    .iter()
                    .any(|put_note| put_note.note == note && self.holds_place(put_note, &put_notes))
        };
        let leaves_a_note_loaded = applied.remove_notes.is_empty()
            || self.notes_held().count() <= applied.remove_notes.len()
            || loaded_notes
                .iter()
                .any(|note| !applied.remove_notes.contains(note));
        let ready = leaves_a_note_loaded
            && present.put.iter().all(|put| is_loaded(put.block.id()))
            && applied.put.iter().all(|put| note_has_place(put.note))
            && applied
                .put
                .iter()
                .all(|put| self.lands_among_loaded(put, applied));
        ready.then_some(applied)
    }

    pub(crate) fn note_block_counts(&self) -> HashMap<NoteId, u64> {
        (self.notes_held())
            .chain(&self.notes_deleted_by_steps)
            .map(|summary| (summary.id, summary.block_count))
            .collect()
    }

    pub(crate) fn notes_held(&self) -> impl Iterator<Item = &NoteSummary> {
        (self.notebook().into_iter()).flat_map(|notebook| &notebook.notes)
    }

    fn placed(&self, patch: &Patch) -> Patch {
        Patch {
            put_notes: self.places_in_note_order(patch),
            ..patch.clone()
        }
    }

    fn holds_place(&self, put_note: &PutNote, put_notes: &[PutNote]) -> bool {
        let loaded = self.loaded_blocks();
        let is_put = |other| put_notes.iter().any(|put| put.note == other);
        let is_whole = |other| {
            let count = loaded.iter().filter(|held| held.note == other).count();
            self.note_is_loaded_whole(other, count)
        };
        match put_note.place {
            NotePlace::After(other) => {
                is_put(other)
                    || loaded
                        .iter()
                        .rposition(|held| held.note == other)
                        .is_some_and(|last| {
                            last + 1 < loaded.len() || self.reaches_end() || is_whole(other)
                        })
            }
            NotePlace::Before(other) => {
                is_put(other)
                    || loaded
                        .iter()
                        .position(|held| held.note == other)
                        .is_some_and(|first| first > 0 || self.reaches_start() || is_whole(other))
            }
            NotePlace::AtEnd => self.reaches_end() || self.notes_held().next().is_none(),
        }
    }

    fn lands_among_loaded(&self, put: &NoteBlock, applied: &Patch) -> bool {
        let loaded = self.loaded_blocks();
        let in_place = loaded.iter().any(|loaded| {
            loaded.block.id() == put.block.id()
                && loaded.note == put.note
                && loaded.block.order_key() == put.block.order_key()
        });
        if in_place {
            return true;
        }
        let moves = |block: BlockId| {
            applied.remove.contains(&block)
                || applied.put.iter().any(|other| other.block.id() == block)
        };
        let loaded_of_note = loaded
            .iter()
            .filter(|note_block| note_block.note == put.note)
            .count();
        if loaded_of_note == 0 || self.note_is_loaded_whole(put.note, loaded_of_note) {
            return true;
        }
        let staying: Vec<usize> = (0..loaded.len())
            .filter(|&place| loaded[place].note == put.note && !moves(loaded[place].block.id()))
            .collect();
        let (Some(&first), Some(&last)) = (staying.first(), staying.last()) else {
            return false;
        };
        let key = put.block.order_key();
        let has_before = staying
            .iter()
            .any(|&place| loaded[place].block.order_key() < key);
        let has_after = staying
            .iter()
            .any(|&place| loaded[place].block.order_key() > key);
        let of_another_note = |other: &NoteBlock| other.note != put.note;
        let note_starts_loaded =
            loaded[..first].iter().any(of_another_note) || self.reaches_start();
        let note_ends_loaded = loaded[last + 1..].iter().any(of_another_note) || self.reaches_end();
        (has_before || note_starts_loaded) && (has_after || note_ends_loaded)
    }

    pub(crate) fn note_is_loaded_whole(&self, note: NoteId, loaded_of_note: usize) -> bool {
        self.notebook()
            .and_then(|notebook| notebook.notes.iter().find(|summary| summary.id == note))
            .is_some_and(|summary| {
                u64::try_from(loaded_of_note).is_ok_and(|loaded| loaded == summary.block_count)
            })
    }

    fn read_for(&mut self, undo_or_redo: UndoOrRedo) -> bool {
        if self.patch_for(undo_or_redo).is_some() {
            return false;
        }
        let Some((note, part)) = self.first_read_for(undo_or_redo) else {
            return false;
        };
        self.load_note(note, part);
        true
    }

    fn read_on_for(&mut self, undo_or_redo: UndoOrRedo) -> bool {
        if self.patch_for(undo_or_redo).is_some()
            || self.reaches_end()
            || self.is_reading_more(Direction::Forward)
        {
            return false;
        }
        let (Some(step), Some(notebook)) = (self.step_for(undo_or_redo), self.notebook()) else {
            return false;
        };
        let notes = step.notes();
        let blocks_of_step: u64 = notebook
            .notes
            .iter()
            .filter(|summary| notes.contains(&summary.id))
            .map(|summary| summary.block_count)
            .sum();
        let block_beside = u64::from(step.adds_or_removes_notes());
        let count = blocks_of_step.saturating_add(block_beside);
        if count == 0 {
            return false;
        }
        self.read_more(Direction::Forward, u32::try_from(count).unwrap_or(u32::MAX));
        true
    }

    fn first_read_for(&self, undo_or_redo: UndoOrRedo) -> Option<(NoteId, NotePart)> {
        const PAST_A_NOTE: NotePart = NotePart::Last(BLOCKS_READ_TO_REACH_A_NOTE_S_END);
        let step = self.step_for(undo_or_redo)?;
        let applied = step.patch_to(undo_or_redo);
        let changed = step.notes();
        let notes = &self.notebook()?.notes;
        let position_of = |note: NoteId| notes.iter().position(|summary| summary.id == note);
        let first_changed = notes
            .iter()
            .position(|summary| changed.contains(&summary.id));
        let first_beside_a_place = (self.places_in_note_order(applied).into_iter())
            .filter_map(|put_note| match put_note.place {
                NotePlace::After(other) => Some((position_of(other)?, other, PAST_A_NOTE)),
                NotePlace::Before(other) => Some((position_of(other)?, other, NotePart::Whole)),
                NotePlace::AtEnd => None,
            })
            .filter(|(position, _, _)| first_changed.is_none_or(|first| *position < first))
            .min_by_key(|(position, _, _)| *position);
        if let Some((_, beside, part)) = first_beside_a_place {
            return Some((beside, part));
        }
        let first = first_changed?;
        let note_before = first.checked_sub(1).map(|before| notes[before].id);
        match note_before {
            Some(before) if applied.remove_notes.contains(&notes[first].id) => {
                Some((before, PAST_A_NOTE))
            }
            _ => Some((notes[first].id, NotePart::Whole)),
        }
    }
}
