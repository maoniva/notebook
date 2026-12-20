use std::collections::{HashMap, HashSet};

use notebook_model::{BlockId, NoteBlock, NoteId, OrderKey};

use crate::undo_step::{UndoOrRedo, UndoStep};

/// Lets go of the steps that can no longer be made once a note is gone, or another device changed the notes.
///
/// A step that changes a note that is gone goes, and so does each one that would be made after it that meets a step
/// let go of: both change the same block, one puts a block where the other left one, or one adds or removes a note the
/// other changes. A step that would leave a note with no block goes too, as when a step let go of, or another device,
/// removed the note's other blocks. Every other step is whole, whatever else it changes, and stays.
#[derive(Debug)]
pub struct StepsLetGo {
    undo_or_redo: UndoOrRedo,
    notes: HashSet<NoteId>,
    notes_added_or_removed: HashSet<NoteId>,
    blocks: HashSet<BlockId>,
    block_places_taken: HashSet<(NoteId, OrderKey)>,
    note_block_counts: HashMap<NoteId, u64>,
}

impl StepsLetGo {
    /// For the steps to undo or to redo when `note_block_counts` says how many blocks each note holds, in the
    /// notebook or moved to Recently Deleted by one of the steps. A note it does not name is taken to hold none.
    pub fn with_note_block_counts(
        undo_or_redo: UndoOrRedo,
        note_block_counts: &HashMap<NoteId, u64>,
    ) -> Self {
        Self {
            undo_or_redo,
            notes: HashSet::new(),
            notes_added_or_removed: HashSet::new(),
            blocks: HashSet::new(),
            block_places_taken: HashSet::new(),
            note_block_counts: note_block_counts.clone(),
        }
    }

    /// For the steps to undo or to redo once `notes` are out of their reach, gone or come without a step that brings
    /// them back, when `note_block_counts` says how many blocks each note holds, as
    /// [`StepsLetGo::with_note_block_counts`] takes them.
    pub fn once_out_of_reach(
        notes: &[NoteId],
        undo_or_redo: UndoOrRedo,
        note_block_counts: &HashMap<NoteId, u64>,
    ) -> Self {
        Self {
            notes_added_or_removed: notes.iter().copied().collect(),
            ..Self::with_note_block_counts(undo_or_redo, note_block_counts)
        }
    }

    /// For the steps to redo that come back if `latest`, the latest undo step, is cancelled, once `notes` are out of
    /// reach. `note_block_counts` says how many blocks each note holds now, with `latest` made. `latest` must be a step
    /// kept by those counts, one that leaves no note without a block when it is undone.
    pub fn to_redo_once_cancelled(
        latest: &UndoStep,
        notes: &[NoteId],
        note_block_counts: &HashMap<NoteId, u64>,
    ) -> Self {
        let mut steps_let_go = Self::once_out_of_reach(notes, UndoOrRedo::Undo, note_block_counts);
        let counts_once_cancelled = steps_let_go.note_block_counts_after(latest);
        (steps_let_go.note_block_counts).extend(counts_once_cancelled.unwrap_or_default());
        Self {
            undo_or_redo: UndoOrRedo::Redo,
            ..steps_let_go
        }
    }

    /// The steps kept of `steps`, both from the next that would be made. `undo_step_of` gives the undo step of one.
    pub fn steps_kept<Step>(
        mut self,
        steps: impl Iterator<Item = Step>,
        undo_step_of: impl Fn(&Step) -> &UndoStep,
    ) -> Vec<Step> {
        steps
            .filter(|step| self.keeps_next(undo_step_of(step)))
            .collect()
    }

    fn keeps_next(&mut self, step: &UndoStep) -> bool {
        let counts_after = (self.note_block_counts_after(step)).filter(|_| !self.meets(step));
        let Some(counts_after) = counts_after else {
            self.let_go_of(step);
            return false;
        };
        self.note_block_counts.extend(counts_after);
        true
    }

    fn meets(&self, step: &UndoStep) -> bool {
        let in_note_added_or_removed =
            (step.notes().iter()).any(|note| self.notes_added_or_removed.contains(note));
        in_note_added_or_removed
            || (step.notes_added_or_removed()).any(|note| self.notes.contains(&note))
            || step.blocks().any(|block| self.blocks.contains(&block))
            || (step.patch_to(self.undo_or_redo).block_places())
                .any(|place| self.block_places_taken.contains(&place))
    }

    fn let_go_of(&mut self, step: &UndoStep) {
        self.notes.extend(step.notes());
        self.notes_added_or_removed
            .extend(step.notes_added_or_removed());
        self.blocks.extend(step.blocks());
        self.block_places_taken
            .extend(step.patch_to(self.undo_or_redo.reversed()).block_places());
    }

    fn note_block_counts_after(&self, step: &UndoStep) -> Option<HashMap<NoteId, u64>> {
        let made = step.patch_to(self.undo_or_redo);
        let blocks_put = |put: &[NoteBlock], note: NoteId| {
            let of_note = put.iter().filter(|put| put.note == note).count();
            u64::try_from(of_note).unwrap_or(u64::MAX)
        };
        let before = &step.patch_to(self.undo_or_redo.reversed()).put;
        (step.notes().into_iter())
            .map(|note| {
                let count = self.note_block_counts.get(&note).copied().unwrap_or(0);
                let (put, taken) = (blocks_put(&made.put, note), blocks_put(before, note));
                let after = count.saturating_add(put).saturating_sub(taken);
                let empties = put < taken && after == 0 && !made.remove_notes.contains(&note);
                (!empties).then_some((note, after))
            })
            .collect()
    }
}

/// Lets go of the next of the steps to redo that `touched` names, and of each that would be redone after it.
pub fn cut_redo(undone: &mut Vec<UndoStep>, touched: impl Fn(&UndoStep) -> bool) {
    if let Some(soonest) = undone.iter().rposition(touched) {
        undone.drain(..=soonest);
    }
}

/// Lets go of the steps to redo `undone`, the next one last, that `steps_let_go` does not keep.
pub fn let_go_of_redo(undone: &mut Vec<UndoStep>, steps_let_go: StepsLetGo) {
    *undone = steps_let_go.steps_kept(undone.drain(..).rev(), |step| step);
    undone.reverse();
}
