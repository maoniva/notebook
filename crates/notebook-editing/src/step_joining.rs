use std::time::Duration;

use notebook_model::{NoteId, Time};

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
pub enum Burst {
    Typing,
    Deleting,
}

impl StepJoining {
    pub(crate) const fn burst(self) -> Option<Burst> {
        match self {
            Self::Typing | Self::TypingNewWord => Some(Burst::Typing),
            Self::Deleting => Some(Burst::Deleting),
            Self::Alone => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenStep {
    pub note: NoteId,
    pub burst: Burst,
    pub began: Time,
    pub last_edit: Time,
}

impl OpenStep {
    pub fn is_joined_by(&self, joining: StepJoining, note: NoteId, time: Time) -> bool {
        let ends_at_the_word = joining == StepJoining::TypingNewWord
            && time.since(self.began) >= TYPING_THAT_ENDS_AT_THE_NEXT_WORD;
        self.note == note
            && joining.burst() == Some(self.burst)
            && time.since(self.last_edit) < PAUSE_THAT_ENDS_A_STEP
            && !ends_at_the_word
    }
}
