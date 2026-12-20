use std::collections::VecDeque;
use std::time::Duration;

use icu_segmenter::GraphemeClusterSegmenter;
use notebook_model::{BlockId, NoteBlock, NoteId, Time};

use crate::edit::changes_nothing;
use crate::{Patch, PlannedEdit};

const PAUSE_THAT_ENDS_A_STEP: Duration = Duration::from_millis(500);

const TYPING_THAT_ENDS_AT_THE_NEXT_WORD: Duration = Duration::from_secs(10);

/// How an edit is recorded among the undo steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepJoining {
    /// The edit puts typed text in, splits the block for a line break, or deletes the selection that Return types
    /// over. It joins the open undo step when that step is typing in the same note.
    Typing,
    /// The edit puts typed text in that holds the first letter of a word. It joins as [`StepJoining::Typing`] does,
    /// until ten seconds after the step began.
    TypingNewWord,
    /// The edit deletes by a character or a word, or deletes a range with nothing typed in its place, as Backspace
    /// over a selection, the platform and a composition over several blocks do. It joins the open undo step when
    /// that step is deleting in the same note, however long ago that step began.
    Deleting,
    /// The edit is an undo step of its own, and ends the open one.
    Alone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Burst {
    Typing,
    Deleting,
}

impl StepJoining {
    const fn burst(self) -> Option<Burst> {
        match self {
            Self::Typing | Self::TypingNewWord => Some(Burst::Typing),
            Self::Deleting => Some(Burst::Deleting),
            Self::Alone => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenStep {
    note: NoteId,
    burst: Burst,
    began: Time,
    last_edit: Time,
}

impl OpenStep {
    fn is_joined_by(&self, joining: StepJoining, note: NoteId, time: Time) -> bool {
        let ends_at_the_word = joining == StepJoining::TypingNewWord
            && time.since(self.began) >= TYPING_THAT_ENDS_AT_THE_NEXT_WORD;
        self.note == note
            && joining.burst() == Some(self.burst)
            && time.since(self.last_edit) < PAUSE_THAT_ENDS_A_STEP
            && !ends_at_the_word
    }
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
        self.patch.names_block(block) || self.inverse.names_block(block)
    }

    fn changes_nothing(&self) -> bool {
        changes_nothing(&self.patch, &self.inverse)
    }

    fn puts_in_one_character(&self) -> bool {
        let ([after], [before]) = (self.patch.put.as_slice(), self.inverse.put.as_slice()) else {
            return false;
        };
        let (after, before) = (after.block.text(), before.block.text());
        let end = self.patch.selection.head.text_offset.get();
        let grown = after.len().saturating_sub(before.len());
        let start = end.saturating_sub(grown);
        let kept = (after.get(..start), after.get(end..));
        (before.get(..start), before.get(start..)) == kept
            && after.get(start..end).is_some_and(is_one_character)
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

/// A block a change from another device wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrittenBlock<'a> {
    /// The change put the block, which now holds this.
    Put(&'a NoteBlock),
    /// The change removed the block.
    Removed(BlockId),
}

impl WrittenBlock<'_> {
    const fn put(&self) -> Option<&NoteBlock> {
        match self {
            Self::Put(put) => Some(put),
            Self::Removed(_) => None,
        }
    }

    const fn id(&self) -> BlockId {
        match self {
            Self::Put(put) => put.block.id(),
            Self::Removed(block) => *block,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DoneStep {
    step: UndoStep,
    made_latest_again: bool,
}

impl DoneStep {
    const fn recorded(step: UndoStep) -> Self {
        Self {
            step,
            made_latest_again: false,
        }
    }
}

fn is_one_character(text: &str) -> bool {
    let boundaries = GraphemeClusterSegmenter::new().segment_str(text);
    boundaries.filter(|&boundary| boundary > 0).count() == 1
}

fn cut_redo(undone: &mut Vec<UndoStep>, touched: impl Fn(&UndoStep) -> bool) -> bool {
    let soonest = undone.iter().rposition(touched);
    if let Some(soonest) = soonest {
        undone.drain(..=soonest);
    }
    soonest.is_some()
}

/// The undo steps of an open notebook, the latest last, and the steps undone that Redo can make again.
///
/// Typed text joins the open undo step, and so does deleting by a character or a word. A step ends on a switch
/// between the two, on a pause of 500 ms, at the first word begun ten seconds or more after the step began, on Undo,
/// on Redo, on an edit recorded [`StepJoining::Alone`], on an edit in another note, on an edit that adds or removes
/// notes, and when [`UndoSteps::end_step`] is called, as for Return or a moved caret. The steps are told the time of
/// each edit and read no clock. A new step drops the steps that could be redone. It keeps the latest
/// [`UndoSteps::KEPT`] steps.
///
/// A step whose edits cancel out is dropped, and the steps that could be redone before it are back. So are the two
/// steps of a single character typed or composed and then deleted, a letter with its accents or an emoji of several
/// code points among them, unless cancelling a later step, Undo or Redo made the character's step the latest again.
/// Longer text typed in one step and then deleted stays two steps, since Undo brings the text back. Of letters typed as
/// steps of their own and then deleted, Undo brings back all but the last. A Return taken back and a character deleted
/// and then typed again stay two steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoSteps {
    done: VecDeque<DoneStep>,
    undone: Vec<UndoStep>,
    open_step: Option<OpenStep>,
    undone_before_latest: Vec<UndoStep>,
}

impl UndoSteps {
    /// How many undo steps are kept: an older one is let go of when a new one would pass this.
    pub const KEPT: usize = 500;

    /// Records a planned edit that was applied at `time`, joining it to the open undo step or starting a new one, and
    /// drops the steps that could be redone. When the edit cancels the open step out, or deletes the one character
    /// the latest step typed, it records nothing: the latest step goes, and the steps that could be redone before it
    /// are back. A step that cancelling a later one, Undo or Redo made the latest again is not dropped for its
    /// character.
    pub fn record(&mut self, planned: PlannedEdit, joining: StepJoining, time: Time) {
        let undone_before = std::mem::take(&mut self.undone);
        let step = UndoStep {
            patch: planned.patch,
            inverse: planned.inverse,
        };
        let notes = step.notes();
        let burst_in_note = match (joining.burst(), notes.as_slice()) {
            (Some(burst), [note]) if !step.adds_or_removes_notes() => Some((burst, *note)),
            _ => None,
        };
        let joined_to = self.open_step.filter(|open| {
            burst_in_note.is_some_and(|(_, note)| open.is_joined_by(joining, note, time))
        });
        let joins_open_step = joined_to.is_some();
        if self.drop_cancelled_by(&step, joining, joins_open_step) {
            return;
        }
        match self.done.pop_back() {
            Some(open) if joins_open_step => {
                (self.done).push_back(DoneStep::recorded(open.step.joined(&step)));
            }
            earlier => {
                self.done.extend(earlier);
                self.done.push_back(DoneStep::recorded(step));
                self.undone_before_latest = undone_before;
            }
        }
        if self.done.len() > Self::KEPT {
            self.done.pop_front();
        }
        self.open_step = burst_in_note.map(|(burst, note)| OpenStep {
            note,
            burst,
            began: joined_to.map_or(time, |open| open.began),
            last_edit: time,
        });
    }

    fn drop_cancelled_by(
        &mut self,
        step: &UndoStep,
        joining: StepJoining,
        joins_open_step: bool,
    ) -> bool {
        let Some(latest) = self.done.back() else {
            return false;
        };
        let deletes_the_character_typed = joining == StepJoining::Deleting
            && !latest.made_latest_again
            && !latest.step.adds_or_removes_notes()
            && latest.step.puts_in_one_character();
        if !(joins_open_step || deletes_the_character_typed)
            || !latest.step.joined(step).changes_nothing()
        {
            return false;
        }
        self.done.pop_back();
        self.end_step();
        self.undone = std::mem::take(&mut self.undone_before_latest);
        self.mark_step_made_latest_again();
        true
    }

    fn mark_step_made_latest_again(&mut self) {
        if let Some(latest) = self.done.back_mut() {
            latest.made_latest_again = true;
        }
    }

    /// Joins the latest undo step to the one before it, as one step that ends, for an action that makes two edits,
    /// such as a composition over a selection across blocks, which deletes the selection and then puts its text in.
    /// Two steps of which one adds or removes notes stay two, as typing does not join such a step either. Two steps
    /// that cancel each other out are both dropped, and the steps that could be redone before them stay dropped.
    pub fn join_latest_two(&mut self) {
        self.end_step();
        let mut latest = self.done.iter().rev().map(|done| &done.step).take(2);
        let (Some(later), Some(earlier)) = (latest.next(), latest.next()) else {
            return;
        };
        if later.adds_or_removes_notes() || earlier.adds_or_removes_notes() {
            return;
        }
        self.undone_before_latest.clear();
        if let (Some(later), Some(earlier)) = (self.done.pop_back(), self.done.pop_back()) {
            let joined = earlier.step.joined(&later.step);
            if joined.changes_nothing() {
                self.mark_step_made_latest_again();
            } else {
                self.done.push_back(DoneStep::recorded(joined));
            }
        }
    }

    /// Ends the open undo step, so the next edit starts a new one.
    pub const fn end_step(&mut self) {
        self.open_step = None;
    }

    /// The undo step Undo would reverse.
    #[must_use]
    pub fn step_to_undo(&self) -> Option<&UndoStep> {
        self.done.back().map(|done| &done.step)
    }

    /// The undo step Redo would make again.
    #[must_use]
    pub fn step_to_redo(&self) -> Option<&UndoStep> {
        self.undone.last()
    }

    /// Records that the step to undo was undone, so Redo can make it again.
    pub fn undone(&mut self) {
        self.end_step();
        if let Some(done) = self.done.pop_back() {
            self.undone.push(done.step);
        }
        self.undone_before_latest.clear();
        self.mark_step_made_latest_again();
    }

    /// Lets go of the steps that could no longer be undone or redone once `note` is removed with no undo step, as a
    /// blank note is when it is left. A step that changes that note alone goes, and the others are still whole,
    /// since it changed no block of theirs. A step that changes it and other notes goes with every step before it,
    /// since those were recorded on blocks that step changed. The steps to redo that would come back if the latest step
    /// were cancelled go too.
    pub fn forget_note(&mut self, note: NoteId) {
        self.undone_before_latest.clear();
        let reaches_others = |step: &UndoStep| {
            let notes = step.notes();
            notes.contains(&note) && notes.len() > 1
        };
        if let Some(latest) = (self.done.iter()).rposition(|done| reaches_others(&done.step)) {
            self.done.drain(..=latest);
        }
        (self.done).retain(|done| !done.step.notes().contains(&note));
        if self.undone.iter().any(reaches_others) {
            self.undone.clear();
        }
        self.undone.retain(|step| !step.notes().contains(&note));
        if self.open_step.is_some_and(|open| open.note == note) {
            self.open_step = None;
        }
    }

    /// Cuts the history where a change from another device wrote the blocks `written` and took away `notes`, since a
    /// step that names one of them was planned against what the change replaced: the newest step to undo that names
    /// one goes, with every older step, and the step to redo that names one goes, with every step that would be
    /// redone after it. Steps newer than the cut name none of them, so they stay whole. The steps to redo that come
    /// back if the latest step is cancelled are cut as the steps to redo are, which alone does not end the open step.
    ///
    /// A block written exactly as it is here cuts nothing: as the newest step done that names it left it, or, when no
    /// step done does, as the next step to redo that names it expects it, one that would come back among them.
    pub fn cut_at_remote_change(&mut self, written: &[WrittenBlock<'_>], notes: &[NoteId]) {
        let changed: Vec<BlockId> = (written.iter())
            .filter(|written| !self.holds_already(written))
            .map(WrittenBlock::id)
            .collect();
        let touched = |step: &UndoStep| {
            changed.iter().any(|block| step.names_block(*block))
                || step.notes().iter().any(|note| notes.contains(note))
        };
        cut_redo(&mut self.undone_before_latest, touched);
        let redo_cut = cut_redo(&mut self.undone, touched);
        let newest_done = self.done.iter().rposition(|done| touched(&done.step));
        if let Some(newest) = newest_done {
            self.done.drain(..=newest);
        }
        if newest_done.is_some() || redo_cut {
            self.end_step();
        }
        if self.done.is_empty() {
            self.undone_before_latest.clear();
        }
    }

    fn holds_already(&self, written: &WrittenBlock<'_>) -> bool {
        let done = self.done.iter().rev().map(|done| &done.step.patch);
        let undone = self.undone.iter().rev().map(|step| &step.inverse);
        let undone_before = (self.undone_before_latest.iter().rev()).map(|step| &step.inverse);
        done.chain(undone)
            .chain(undone_before)
            .find(|patch| patch.names_block(written.id()))
            .is_some_and(|patch| patch.put_of(written.id()) == written.put())
    }

    /// Records that the step to redo was made again, so Undo can reverse it.
    pub fn redone(&mut self) {
        self.end_step();
        if let Some(step) = self.undone.pop() {
            self.done.push_back(DoneStep {
                step,
                made_latest_again: true,
            });
        }
        self.undone_before_latest.clear();
    }
}
