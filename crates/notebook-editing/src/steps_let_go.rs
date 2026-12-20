use std::collections::{HashMap, HashSet};

use notebook_model::{BlockId, NoteBlock, NoteId, OrderKey};

use crate::undo_step::{UndoOrRedo, UndoStep};

/// Says which steps can no longer be made once a note is gone, told them one by one from the next that would be made.
///
/// A step that changes the note goes, and so does each one that would be made after it that meets a step let go of:
/// both change the same block, one puts a block where the other left one, or one adds or removes a note the other
/// changes. A step that would leave a note with no block goes too, as when a step let go of removed the note's other
/// blocks. Every other step is whole, whatever else it changes, and stays.
#[derive(Debug)]
pub struct StepsLetGo {
    way: UndoOrRedo,
    notes: HashSet<NoteId>,
    notes_added_or_removed: HashSet<NoteId>,
    blocks: HashSet<BlockId>,
    block_places_taken: HashSet<(NoteId, OrderKey)>,
    block_counts: HashMap<NoteId, u64>,
}

impl StepsLetGo {
    /// For the steps to make the `way` given once `note` is gone, when the notes hold as many blocks as
    /// `block_counts` says.
    pub fn once_gone(note: NoteId, way: UndoOrRedo, block_counts: &HashMap<NoteId, u64>) -> Self {
        Self {
            way,
            notes: HashSet::new(),
            notes_added_or_removed: HashSet::from([note]),
            blocks: HashSet::new(),
            block_places_taken: HashSet::new(),
            block_counts: block_counts.clone(),
        }
    }

    /// Whether `step`, the next that would be made, goes.
    pub fn takes(&mut self, step: &UndoStep) -> bool {
        let counts_after = self.block_counts_after(step);
        let goes = self.meets(step) || counts_after.is_none();
        if goes {
            self.let_go_of(step);
        }
        self.block_counts
            .extend(counts_after.filter(|_| !goes).into_iter().flatten());
        goes
    }

    fn meets(&self, step: &UndoStep) -> bool {
        let in_note_added_or_removed =
            (step.notes().iter()).any(|note| self.notes_added_or_removed.contains(note));
        in_note_added_or_removed
            || (step.notes_added_or_removed()).any(|note| self.notes.contains(&note))
            || step.blocks().any(|block| self.blocks.contains(&block))
            || (step.patch_to(self.way).block_places())
                .any(|place| self.block_places_taken.contains(&place))
    }

    fn let_go_of(&mut self, step: &UndoStep) {
        self.notes.extend(step.notes());
        self.notes_added_or_removed
            .extend(step.notes_added_or_removed());
        self.blocks.extend(step.blocks());
        self.block_places_taken
            .extend(step.patch_to(self.way.other()).block_places());
    }

    fn block_counts_after(&self, step: &UndoStep) -> Option<HashMap<NoteId, u64>> {
        let made = step.patch_to(self.way);
        let blocks_put = |put: &[NoteBlock], note: NoteId| {
            let of_note = put.iter().filter(|put| put.note == note).count();
            u64::try_from(of_note).unwrap_or(u64::MAX)
        };
        let before = &step.patch_to(self.way.other()).put;
        (step.notes().into_iter())
            .map(|note| {
                let count = self.block_counts.get(&note).copied().unwrap_or(0);
                let (put, taken) = (blocks_put(&made.put, note), blocks_put(before, note));
                let after = count.saturating_add(put).saturating_sub(taken);
                let empties = put < taken && after == 0 && !made.remove_notes.contains(&note);
                (!empties).then_some((note, after))
            })
            .collect()
    }
}
