use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use notebook_model::{BlockId, NoteBlock, NoteId, Time};

use crate::PlannedEdit;
use crate::steps_let_go::StepsLetGo;
use crate::undo_step::{UndoOrRedo, UndoStep};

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

fn cut_redo(undone: &mut Vec<UndoStep>, touched: impl Fn(&UndoStep) -> bool) {
    if let Some(soonest) = undone.iter().rposition(touched) {
        undone.drain(..=soonest);
    }
}

fn let_go_of_redo(undone: &mut Vec<UndoStep>, steps_let_go: StepsLetGo) {
    *undone = steps_let_go.steps_kept(undone.drain(..).rev(), |step| step);
    undone.reverse();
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
            note_before: None,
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

    /// Keeps `note` as the note `block` is in for the latest undo step, when that step's selection from before it has
    /// its head in `block`.
    pub fn keep_note_before(&mut self, block: BlockId, note: NoteId) {
        if let Some(latest) = self.done.back_mut()
            && latest.step.inverse.selection.head.block == block
        {
            latest.step.note_before.get_or_insert(note);
        }
    }

    /// Lets go of the steps that could no longer be undone or redone once `note` leaves the notebook with no undo
    /// step, as a note deleted from the note list does: each step that changes it, and each older one, or later one
    /// to redo, that meets a step let go of, since it was recorded on what that step changed: both change the same
    /// block, one puts a block where the other left one, or one changes a note the other adds or removes. A step that
    /// would leave a note with no block goes too, as when a step let go of removed the note's other blocks. Every other
    /// step is still whole, and stays. `note_block_counts` says how many blocks each note still in the notebook holds.
    pub fn forget_note(&mut self, note: NoteId, note_block_counts: &HashMap<NoteId, u64>) {
        self.undone_before_latest.clear();
        self.let_go_of_done_and_undone(|undo_or_redo| {
            StepsLetGo::once_gone(note, undo_or_redo, note_block_counts)
        });
    }

    /// Lets go of the steps that could no longer be undone once `note`, which is blank, is removed by `removal` with
    /// no undo step, as it is when the caret leaves it for `went_to`. The steps done go as
    /// [`UndoSteps::forget_note`] lets them go.
    ///
    /// Every step to redo stays: the first that changes the note now also brings it back, so one Redo gives back the
    /// note with the text that was undone. A note made by the latest step with nothing to redo in it leaves no step,
    /// and the steps that could be redone before it was made are back.
    pub fn leave_blank_note(
        &mut self,
        note: NoteId,
        removal: &PlannedEdit,
        went_to: Option<NoteId>,
        note_block_counts: &HashMap<NoteId, u64>,
    ) {
        let brings_back = UndoStep {
            patch: removal.inverse.clone(),
            inverse: removal.patch.clone(),
            note_before: went_to,
        };
        for waiting in [&mut self.undone, &mut self.undone_before_latest] {
            let soonest = waiting
                .iter_mut()
                .rev()
                .find(|step| step.notes().contains(&note));
            if let Some(soonest) = soonest {
                *soonest = brings_back.joined(soonest);
            }
        }
        let latest_made_it = self
            .done
            .back()
            .is_some_and(|done| done.step.makes_note(note));
        let steps_let_go = StepsLetGo::once_gone(note, UndoOrRedo::Undo, note_block_counts);
        if !self.let_go_of_done(steps_let_go) {
            return;
        }
        let undone_before = std::mem::take(&mut self.undone_before_latest);
        if latest_made_it && self.undone.is_empty() {
            self.undone = undone_before;
        }
    }

    fn let_go_of_done_and_undone(
        &mut self,
        steps_let_go_for: impl Fn(UndoOrRedo) -> StepsLetGo,
    ) -> bool {
        let lets_go_of_latest = self.let_go_of_done(steps_let_go_for(UndoOrRedo::Undo));
        let_go_of_redo(&mut self.undone, steps_let_go_for(UndoOrRedo::Redo));
        lets_go_of_latest
    }

    fn let_go_of_done(&mut self, steps_let_go: StepsLetGo) -> bool {
        let latest = self.done.len().checked_sub(1);
        let kept = steps_let_go.steps_kept(self.done.drain(..).enumerate().rev(), |(_, done)| {
            &done.step
        });
        let lets_go_of_latest = latest != kept.first().map(|(place, _)| *place);
        self.done = kept.into_iter().rev().map(|(_, done)| done).collect();
        if lets_go_of_latest {
            self.end_step();
        }
        lets_go_of_latest
    }

    /// Cuts the history where a change from another device wrote the blocks `written` and took away or brought in
    /// `notes`, since a step that names one of them was planned against what the change replaced: the newest step to
    /// undo that names one goes, with every older step, and the step to redo that names one goes, with every step that
    /// would be redone after it. Steps newer than the cut name none of them, so they stay whole. The steps to redo that
    /// come back if the latest step is cancelled are cut as the steps to redo are, which alone does not end the open
    /// step.
    ///
    /// A step that makes or removes a note is touched by any block put in that note, since it would remove the note
    /// with the block, or make a note that is there.
    ///
    /// A block written exactly as it is here cuts nothing: as the newest step done that names it left it, or, when no
    /// step done does, as the next step to redo that names it expects it, one that would come back among them.
    ///
    /// Of the steps left, each that would leave a note with no block goes too, as when the change removed the note's
    /// other blocks, with each step that meets it, as [`UndoSteps::forget_note`] lets them go. `note_block_counts` says
    /// how many blocks each note in the notebook holds after the change. The steps to redo that come back if the latest
    /// step is cancelled go by what each note would hold without that step, and all go when that step does.
    pub fn cut_at_remote_change(
        &mut self,
        written: &[WrittenBlock<'_>],
        notes: &[NoteId],
        note_block_counts: &HashMap<NoteId, u64>,
    ) {
        let step_count_before = self.done.len() + self.undone.len();
        let changed: Vec<&WrittenBlock<'_>> = (written.iter())
            .filter(|written| !self.holds_already(written))
            .collect();
        let touched = |step: &UndoStep| {
            changed.iter().any(|written| {
                step.names_block(written.id())
                    || (written.put()).is_some_and(|put| {
                        step.notes_added_or_removed().any(|note| note == put.note)
                    })
            }) || step.notes().iter().any(|note| notes.contains(note))
        };
        cut_redo(&mut self.undone_before_latest, touched);
        cut_redo(&mut self.undone, touched);
        if let Some(newest) = self.done.iter().rposition(|done| touched(&done.step)) {
            self.done.drain(..=newest);
        }
        let lets_go_of_latest = self.let_go_of_done_and_undone(|undo_or_redo| {
            StepsLetGo::with_note_block_counts(undo_or_redo, note_block_counts)
        });
        if self.done.len() + self.undone.len() < step_count_before {
            self.end_step();
        }
        match self.done.back() {
            Some(latest) if !lets_go_of_latest => let_go_of_redo(
                &mut self.undone_before_latest,
                StepsLetGo::to_redo_once_cancelled(&latest.step, note_block_counts),
            ),
            _ => self.undone_before_latest.clear(),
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
