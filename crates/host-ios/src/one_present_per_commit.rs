/// When the iOS host presents a frame: at most one in each Core Animation commit.
///
/// A frame is presented with the commit of the layout pass that draws it (ADR 0010). A layout pass can ask for another
/// within the same commit, as the steps after a pass do when they tell the app something that changes its frame,
/// and UIKit then runs the second pass before the commit ends. A second frame presented in one commit never reaches
/// the screen, which keeps the first; so the second is held, and presented by a layout pass at the next refresh.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OnePresentPerCommit {
    presented_in_commit: bool,
    frame_held: bool,
}

/// Whether a layout pass presents the frame it drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentChoice {
    /// No frame was presented in this commit yet: present it with this commit.
    PresentNow,
    /// A frame was already presented in this commit: present this one at the next refresh instead.
    HoldForNextRefresh,
}

/// What the host does once a commit has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterCommit {
    /// Every frame drawn in the commit was presented with it.
    NothingHeld,
    /// A frame was held: run a layout pass at the next refresh to present it.
    LayOutAtNextRefresh,
}

impl OnePresentPerCommit {
    /// At the start of a commit, with no frame presented or held.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            presented_in_commit: false,
            frame_held: false,
        }
    }

    /// Whether a frame drawn now is presented now, or held for the next refresh.
    pub const fn choose(&mut self) -> PresentChoice {
        if self.presented_in_commit {
            self.frame_held = true;
            PresentChoice::HoldForNextRefresh
        } else {
            PresentChoice::PresentNow
        }
    }

    /// Whether a frame drawn in this commit is held for the next refresh, where a layout pass presents it once the
    /// commit ends: another layout pass in this commit would only hold the next frame too, and keep the commit from
    /// ending.
    #[must_use]
    pub const fn holds_frame_for_next_refresh(&self) -> bool {
        self.frame_held
    }

    /// Notes that a frame reached the layer in this commit.
    pub const fn note_presented(&mut self) {
        self.presented_in_commit = true;
    }

    /// Notes that the frame a layout pass drew in this commit is the one the layer already shows. It stands for the
    /// commit's frame as a presented one does: the app, still wanting a frame, is drawn again at the next refresh,
    /// where another pass within this commit would only lay out again at once, as many times as UIKit allows before
    /// the commit, and keep the main thread from the refresh's display links.
    pub const fn note_already_on_screen(&mut self) {
        self.presented_in_commit = true;
    }

    /// Starts afresh for the next commit, and says whether a frame was held for it.
    pub const fn end_commit(&mut self) -> AfterCommit {
        let held = self.frame_held;
        *self = Self::new();
        if held {
            AfterCommit::LayOutAtNextRefresh
        } else {
            AfterCommit::NothingHeld
        }
    }
}
