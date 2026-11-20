use std::collections::HashSet;

use notebook_editing::{NotePlace, Patch, PlannedEdit, StepJoining, UndoStep};
use notebook_model::{BlockId, NoteId, Time};
use notebook_store::NotePart;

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
        self.undo_steps.record(planned, joining);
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
    pub fn patch_to_undo(&self) -> Option<Patch> {
        self.patch_for(Way::Undo).cloned()
    }

    /// The patch Redo applies: the latest step undone, with the selection after it. `None` when there is none, or
    /// when the blocks it changes are not loaded.
    #[must_use]
    pub fn patch_to_redo(&self) -> Option<Patch> {
        self.patch_for(Way::Redo).cloned()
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

    /// Asks for the whole of the note the step to undo changes, in place of the loaded blocks, when the blocks it
    /// changes are not loaded, and says whether it asked.
    pub fn read_to_undo(&mut self) -> bool {
        self.read_for(Way::Undo)
    }

    /// Asks for the whole of the note the step to redo changes, as [`OpenLibrary::read_to_undo`] does.
    pub fn read_to_redo(&mut self) -> bool {
        self.read_for(Way::Redo)
    }

    /// Applies [`OpenLibrary::patch_to_undo`] at `time`, as an edit made then, and keeps the step for Redo. Does
    /// nothing when that is `None`.
    pub fn undo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_undo() {
            self.apply(&patch, time);
            self.undo_steps.undone();
        }
    }

    /// Applies [`OpenLibrary::patch_to_redo`] at `time`, as an edit made then, and keeps the step for Undo. Does
    /// nothing when that is `None`.
    pub fn redo(&mut self, time: Time) {
        if let Some(patch) = self.patch_to_redo() {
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
            && applied.put.iter().all(|put| note_has_place(put.note));
        ready.then_some(applied)
    }

    fn read_for(&mut self, way: Way) -> bool {
        if self.patch_for(way).is_some() {
            return false;
        }
        let Some(note) = self
            .step_for(way)
            .and_then(|step| step.notes().first().copied())
        else {
            return false;
        };
        self.load_note(note, NotePart::Whole);
        true
    }
}
