use std::collections::HashSet;

use notebook_editing::{NotePlace, Patch, PlannedEdit, StepJoining, UndoStep};
use notebook_model::{BlockId, NoteBlock, NoteId, Time};
use notebook_store::{Direction, NotePart};

use crate::OpenLibrary;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

impl OpenLibrary {
    /// Applies a planned edit's patch made at `time`, as [`OpenLibrary::apply`] does, and records the edit as an undo
    /// step, joined to the open one as `joining` allows.
    pub fn apply_edit(&mut self, planned: PlannedEdit, joining: StepJoining, time: Time) {
        self.apply(&planned.patch, time);
        self.undo_steps.record(planned, joining, time);
    }

    /// Applies a planned edit's patch made at `time`, as [`OpenLibrary::apply`] does, with no undo step, for an edit
    /// that removes notes for good, and lets go of the undo steps that change them, as
    /// [`UndoSteps::forget_note`] does.
    ///
    /// [`UndoSteps::forget_note`]: notebook_editing::UndoSteps::forget_note
    pub fn apply_removing_notes(&mut self, planned: &PlannedEdit, time: Time) {
        self.apply(&planned.patch, time);
        for &note in &planned.patch.remove_notes {
            self.undo_steps.forget_note(note);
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

    /// The patch Undo applies: the inverse of the latest undo step, with the selection from before it. `None` when
    /// there is no step to undo, or when the blocks it changes are not loaded.
    #[must_use]
    pub fn patch_to_undo(&self) -> Option<&Patch> {
        self.patch_for(Way::Undo)
    }

    /// The patch Redo applies: the latest step undone, with the selection after it. `None` when there is none, or
    /// when the blocks it changes are not loaded.
    #[must_use]
    pub fn patch_to_redo(&self) -> Option<&Patch> {
        self.patch_for(Way::Redo)
    }

    /// Whether there is an undo step to undo, loaded or not.
    #[must_use]
    pub fn has_step_to_undo(&self) -> bool {
        self.step_for(Way::Undo).is_some()
    }

    /// Whether there is an undone step to redo, loaded or not.
    #[must_use]
    pub fn has_step_to_redo(&self) -> bool {
        self.step_for(Way::Redo).is_some()
    }

    /// Asks for the whole of the first note in notebook order the step to undo changes, in place of the loaded
    /// blocks, when the blocks it changes are not loaded, and says whether it asked. Once those blocks are taken in,
    /// [`OpenLibrary::read_on_to_undo`] reads the rest of a step that changes several notes.
    pub fn read_to_undo(&mut self) -> bool {
        self.read_for(Way::Undo)
    }

    /// Asks for the whole of the first note the step to redo changes, as [`OpenLibrary::read_to_undo`] does.
    pub fn read_to_redo(&mut self) -> bool {
        self.read_for(Way::Redo)
    }

    /// Asks for more blocks after the loaded ones while the step to undo changes notes that are not all loaded, and
    /// says whether it asked. Asked again after each read is taken in, it reads on until the step can be undone or
    /// the loaded blocks reach the end of the notebook.
    pub fn read_on_to_undo(&mut self) -> bool {
        self.read_on_for(Way::Undo)
    }

    /// Asks for more blocks for the step to redo, as [`OpenLibrary::read_on_to_undo`] does.
    pub fn read_on_to_redo(&mut self) -> bool {
        self.read_on_for(Way::Redo)
    }

    /// Applies [`OpenLibrary::patch_to_undo`] at `time`, as an edit made then, and keeps the step for Redo. Does
    /// nothing when that is `None`.
    pub fn undo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_undo().cloned() {
            self.apply(&patch, time);
            self.undo_steps.undone();
        }
    }

    /// Applies [`OpenLibrary::patch_to_redo`] at `time`, as an edit made then, and keeps the step for Undo. Does
    /// nothing when that is `None`.
    pub fn redo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_redo().cloned() {
            self.apply(&patch, time);
            self.undo_steps.redone();
        }
    }

    fn step_for(&self, way: Way) -> Option<&UndoStep> {
        match way {
            Way::Undo => self.undo_steps.step_to_undo(),
            Way::Redo => self.undo_steps.step_to_redo(),
        }
    }

    fn patch_for(&self, way: Way) -> Option<&Patch> {
        let step = self.step_for(way)?;
        let (applied, present) = match way {
            Way::Undo => (&step.inverse, &step.patch),
            Way::Redo => (&step.patch, &step.inverse),
        };
        let loaded = self.loaded_blocks();
        let loaded_ids: HashSet<BlockId> = loaded
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        let loaded_notes: HashSet<NoteId> =
            loaded.iter().map(|note_block| note_block.note).collect();
        let is_loaded = |id| loaded_ids.contains(&id);
        let note_is_loaded = |note| loaded_notes.contains(&note);
        let note_has_place = |note| {
            note_is_loaded(note)
                || applied.put_notes.iter().any(|put_note| {
                    put_note.note == note
                        && match put_note.place {
                            NotePlace::After(other) | NotePlace::Before(other) => {
                                note_is_loaded(other)
                                    || applied.put_notes.iter().any(|put| put.note == other)
                            }
                            NotePlace::AtEnd => self.reaches_end(),
                        }
                })
        };
        let ready = present.put.iter().all(|put| is_loaded(put.block.id()))
            && applied.put.iter().all(|put| note_has_place(put.note))
            && applied
                .put
                .iter()
                .all(|put| self.lands_among_loaded(put, applied));
        ready.then_some(applied)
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

    fn note_is_loaded_whole(&self, note: NoteId, loaded_of_note: usize) -> bool {
        self.notebook()
            .and_then(|notebook| notebook.notes.iter().find(|summary| summary.id == note))
            .is_some_and(|summary| {
                u64::try_from(loaded_of_note).is_ok_and(|loaded| loaded == summary.block_count)
            })
    }

    fn read_for(&mut self, way: Way) -> bool {
        if self.patch_for(way).is_some() {
            return false;
        }
        let Some(note) = self.first_note_of_step(way) else {
            return false;
        };
        self.load_note(note, NotePart::Whole);
        true
    }

    fn read_on_for(&mut self, way: Way) -> bool {
        if self.patch_for(way).is_some()
            || self.reaches_end()
            || self.is_reading_more(Direction::Forward)
        {
            return false;
        }
        let (Some(step), Some(notebook)) = (self.step_for(way), self.notebook()) else {
            return false;
        };
        let notes = step.notes();
        let blocks_of_step: u64 = notebook
            .notes
            .iter()
            .filter(|summary| notes.contains(&summary.id))
            .map(|summary| summary.block_count)
            .sum();
        if blocks_of_step == 0 {
            return false;
        }
        self.read_more(
            Direction::Forward,
            u32::try_from(blocks_of_step).unwrap_or(u32::MAX),
        );
        true
    }

    fn first_note_of_step(&self, way: Way) -> Option<NoteId> {
        let notes = self.step_for(way)?.notes();
        let in_notebook = self
            .notebook()?
            .notes
            .iter()
            .map(|summary| summary.id)
            .find(|note| notes.contains(note));
        in_notebook.or_else(|| notes.first().copied())
    }
}
