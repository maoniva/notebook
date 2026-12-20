use std::borrow::Borrow;
use std::collections::HashSet;

use notebook_model::{BlockId, NoteId, OrderKey};

use crate::undo_step::UndoStep;

#[derive(Debug, Default)]
struct WhatStepsChanged {
    notes: HashSet<NoteId>,
    notes_added_or_removed: HashSet<NoteId>,
    blocks: HashSet<BlockId>,
    places: HashSet<(NoteId, OrderKey)>,
}

impl WhatStepsChanged {
    fn meets(&self, step: &UndoStep) -> bool {
        let in_note_added_or_removed =
            (step.notes().iter()).any(|note| self.notes_added_or_removed.contains(note));
        in_note_added_or_removed
            || (step.notes_added_or_removed()).any(|note| self.notes.contains(&note))
            || step.blocks().any(|block| self.blocks.contains(&block))
            || step.places().any(|place| self.places.contains(&place))
    }

    fn add(&mut self, step: &UndoStep) {
        self.notes.extend(step.notes());
        self.notes_added_or_removed
            .extend(step.notes_added_or_removed());
        self.blocks.extend(step.blocks());
        self.places.extend(step.places());
    }
}

/// Lets go of the steps of `steps`, the next to make last, that can no longer be made once `note` is gone, and says
/// whether the next to make was one. A step that changes the note goes, and so does each one after it that meets a
/// step let go of: both change the same block, put a block at the same place in a note, or one adds or removes a note
/// the other changes. A step that meets none is whole, whatever else it changes, and stays.
pub fn let_go_of_steps_on<Step: Borrow<UndoStep>>(note: NoteId, steps: &mut Vec<Step>) -> bool {
    let mut let_go = WhatStepsChanged {
        notes_added_or_removed: HashSet::from([note]),
        ..WhatStepsChanged::default()
    };
    let next_goes = steps.last().is_some_and(|next| let_go.meets(next.borrow()));
    let mut kept: Vec<Step> = Vec::with_capacity(steps.len());
    for step in steps.drain(..).rev() {
        if let_go.meets(step.borrow()) {
            let_go.add(step.borrow());
        } else {
            kept.push(step);
        }
    }
    kept.reverse();
    *steps = kept;
    next_goes
}
