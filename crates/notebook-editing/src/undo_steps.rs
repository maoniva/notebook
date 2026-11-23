use std::collections::VecDeque;

use notebook_model::{BlockId, NoteId};

use crate::{Patch, PlannedEdit};

/// How an edit is recorded among the undo steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepJoining {
    /// The edit is typing: text typed over the selection, Return, Backspace or Delete. It joins the open undo step
    /// when that step is typing in the same note.
    Typing,
    /// The edit is an undo step of its own, and ends the open one.
    Alone,
}

/// What one Undo reverses: one edit, or a burst of typing joined into one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoStep {
    /// The patch that makes the step again, with the selection after its last edit.
    pub patch: Patch,
    /// The patch that reverses it, with the selection from before its first edit.
    pub inverse: Patch,
}

impl UndoStep {
    /// The notes the step changes, in the order its patches name them.
    #[must_use]
    pub fn notes(&self) -> Vec<NoteId> {
        let mut notes: Vec<NoteId> = Vec::new();
        let named = (self.patch.put.iter().chain(&self.inverse.put))
            .map(|put| put.note)
            .chain(
                (self.patch.put_notes.iter().chain(&self.inverse.put_notes))
                    .map(|put_note| put_note.note),
            )
            .chain(
                (self.patch.remove_notes.iter())
                    .chain(&self.inverse.remove_notes)
                    .copied(),
            );
        for note in named {
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes
    }

    /// Whether the step puts or removes `block`, either way.
    #[must_use]
    pub fn names_block(&self, block: BlockId) -> bool {
        [&self.patch, &self.inverse].iter().any(|patch| {
            patch.remove.contains(&block) || patch.put.iter().any(|put| put.block.id() == block)
        })
    }

    fn adds_or_removes_notes(&self) -> bool {
        [&self.patch, &self.inverse]
            .iter()
            .any(|patch| !patch.put_notes.is_empty() || !patch.remove_notes.is_empty())
    }

    fn joined(&self, later: &Self) -> Self {
        let mut patch = composed(&self.patch, &later.patch);
        let mut inverse = composed(&later.inverse, &self.inverse);
        let neither_before_nor_after: Vec<BlockId> = patch
            .remove
            .iter()
            .copied()
            .filter(|id| inverse.remove.contains(id))
            .collect();
        patch
            .remove
            .retain(|id| !neither_before_nor_after.contains(id));
        inverse
            .remove
            .retain(|id| !neither_before_nor_after.contains(id));
        Self { patch, inverse }
    }
}

fn composed(earlier: &Patch, later: &Patch) -> Patch {
    let later_puts = |id: BlockId| later.put.iter().any(|put| put.block.id() == id);
    let mut put: Vec<_> = earlier
        .put
        .iter()
        .filter(|put| !later_puts(put.block.id()) && !later.remove.contains(&put.block.id()))
        .cloned()
        .collect();
    put.extend(later.put.iter().cloned());
    let mut remove: Vec<BlockId> = earlier
        .remove
        .iter()
        .copied()
        .filter(|id| !later_puts(*id) && !later.remove.contains(id))
        .collect();
    remove.extend(later.remove.iter().copied());
    Patch {
        put_notes: Vec::new(),
        put,
        remove,
        remove_notes: Vec::new(),
        selection: later.selection,
    }
}

/// The undo steps of an open notebook, the latest last, and the steps undone that Redo can make again.
///
/// Typing joins the open undo step while it stays in one note, whatever moves the selection in between and however
/// long it pauses. A step ends on Undo, on Redo, on an edit recorded [`StepJoining::Alone`], on typing in another
/// note, on an edit that adds or removes notes, and when [`UndoSteps::end_step`] is called, as for a press. A new
/// edit drops the steps that could be redone. It keeps the latest [`UndoSteps::KEPT`] steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoSteps {
    done: VecDeque<UndoStep>,
    undone: Vec<UndoStep>,
    open_typing: Option<NoteId>,
}

impl UndoSteps {
    /// How many undo steps are kept: an older one is let go of when a new one would pass this.
    pub const KEPT: usize = 500;

    /// Records a planned edit that was applied, joining it to the open undo step or starting a new one, and drops the
    /// steps that could be redone.
    pub fn record(&mut self, planned: PlannedEdit, joining: StepJoining) {
        self.undone.clear();
        let step = UndoStep {
            patch: planned.patch,
            inverse: planned.inverse,
        };
        let notes = step.notes();
        let typing_in = match (joining, notes.as_slice()) {
            (StepJoining::Typing, [note]) if !step.adds_or_removes_notes() => Some(*note),
            _ => None,
        };
        let joins = typing_in.is_some() && typing_in == self.open_typing;
        match self.done.pop_back() {
            Some(open) if joins => self.done.push_back(open.joined(&step)),
            Some(earlier) => {
                self.done.push_back(earlier);
                self.done.push_back(step);
            }
            None => self.done.push_back(step),
        }
        if self.done.len() > Self::KEPT {
            self.done.pop_front();
        }
        self.open_typing = typing_in;
    }

    /// Joins the latest undo step to the one before it, as one step that ends, for an action that makes two edits,
    /// such as a composition over a selection across blocks, which deletes the selection and then puts its text in.
    /// Two steps of which one adds or removes notes stay two, as typing does not join such a step either.
    pub fn join_latest_two(&mut self) {
        self.end_step();
        let mut latest = self.done.iter().rev().take(2);
        let (Some(later), Some(earlier)) = (latest.next(), latest.next()) else {
            return;
        };
        if later.adds_or_removes_notes() || earlier.adds_or_removes_notes() {
            return;
        }
        if let (Some(later), Some(earlier)) = (self.done.pop_back(), self.done.pop_back()) {
            self.done.push_back(earlier.joined(&later));
        }
    }

    /// Ends the open undo step, so the next edit starts a new one.
    pub const fn end_step(&mut self) {
        self.open_typing = None;
    }

    /// The undo step Undo would reverse.
    #[must_use]
    pub fn step_to_undo(&self) -> Option<&UndoStep> {
        self.done.back()
    }

    /// The undo step Redo would make again.
    #[must_use]
    pub fn step_to_redo(&self) -> Option<&UndoStep> {
        self.undone.last()
    }

    /// Records that the step to undo was undone, so Redo can make it again.
    pub fn undone(&mut self) {
        self.end_step();
        if let Some(step) = self.done.pop_back() {
            self.undone.push(step);
        }
    }

    /// Lets go of the steps that could no longer be undone or redone once `note` is removed with no undo step, as a
    /// blank note is when it is left. A step that changes that note alone goes, and the others are still whole,
    /// since it changed no block of theirs. A step that changes it and other notes goes with every step before it,
    /// since those were recorded on blocks that step changed.
    pub fn forget_note(&mut self, note: NoteId) {
        let reaches_others = |step: &UndoStep| {
            let notes = step.notes();
            notes.contains(&note) && notes.len() > 1
        };
        if let Some(latest) = self.done.iter().rposition(reaches_others) {
            self.done.drain(..=latest);
        }
        self.done.retain(|step| !step.notes().contains(&note));
        if self.undone.iter().any(reaches_others) {
            self.undone.clear();
        }
        self.undone.retain(|step| !step.notes().contains(&note));
        if self.open_typing == Some(note) {
            self.open_typing = None;
        }
    }

    /// Cuts the history where a change from another device touched `blocks` and took away `notes`, since a step that
    /// names one of them was planned against what the change replaced: the newest step to undo that names one goes,
    /// with every older step, and the step to redo that names one goes, with every step that would be redone after
    /// it. Steps newer than the cut name none of them, so they stay whole.
    pub fn cut_at_remote_change(&mut self, blocks: &[BlockId], notes: &[NoteId]) {
        let touched = |step: &UndoStep| {
            blocks.iter().any(|block| step.names_block(*block))
                || step.notes().iter().any(|note| notes.contains(note))
        };
        let newest_done = self.done.iter().rposition(touched);
        let soonest_redone = self.undone.iter().rposition(touched);
        if let Some(newest) = newest_done {
            self.done.drain(..=newest);
        }
        if let Some(soonest) = soonest_redone {
            self.undone.drain(..=soonest);
        }
        if newest_done.is_some() || soonest_redone.is_some() {
            self.end_step();
        }
    }

    /// Records that the step to redo was made again, so Undo can reverse it.
    pub fn redone(&mut self) {
        self.end_step();
        if let Some(step) = self.undone.pop() {
            self.done.push_back(step);
        }
    }
}
