/// Whether the iOS host runs its layout pass at the end of this turn of the main run loop, before Core Animation
/// commits, rather than at UIKit's next update.
///
/// UIKit runs a layout pass that was asked for at its next update, about a refresh after a key arrives, so a key's
/// frame would reach the screen a refresh later than the turn that handled it allows. A turn in which the person
/// typed lays out before its own commit instead (`docs/research/key-to-glass.md`). Every other turn, a scroll's
/// among them, keeps UIKit's timing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypingTurn {
    typed: bool,
}

impl TypingTurn {
    /// Notes that the person typed in this turn: text from the input system, or a key the app took.
    pub const fn note_typing(&mut self) {
        self.typed = true;
    }

    /// Whether to lay out before this turn's commit, which is so once after typing, and starts the next turn afresh.
    pub const fn lays_out_before_commit(&mut self) -> bool {
        std::mem::replace(&mut self.typed, false)
    }
}
