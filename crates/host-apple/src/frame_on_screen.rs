use host_contract::Frame;

use crate::AfterFailedFrames;

/// The app's frame the screen shows, and whether the host owes the app another though the app asks for none.
#[derive(Debug, Default)]
pub struct FrameOnScreen {
    frame: Option<Frame>,
    owed: Owed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Owed {
    #[default]
    Nothing,
    FrameUntilSeveralFail,
    FrameWhateverFailed,
}

/// What was handed to the graphics card of a frame that was drawn and not presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandedOver {
    /// None of its commands, as when a hidden window gives no drawable.
    Nothing,
    /// Its commands, or some of them, so that the graphics card may tell that it failed them.
    Commands,
}

impl FrameOnScreen {
    /// The frame on screen, unless the app's was never presented or can no longer be relied on.
    #[must_use]
    pub const fn frame(&self) -> Option<&Frame> {
        self.frame.as_ref()
    }

    /// Whether a frame is drawn at the next layout pass though the app asks for none.
    #[must_use]
    pub fn is_owed(&self) -> bool {
        self.owed != Owed::Nothing
    }

    /// Owes the app a frame until one is drawn, whatever the graphics card failed before.
    pub const fn owe(&mut self) {
        self.owed = Owed::FrameWhateverFailed;
    }

    /// Owes the app a frame held for a later layout pass, unless one is owed already, which stays owed as it was: one
    /// owed only until several fail is not owed for longer by being held.
    pub fn owe_held_frame(&mut self) {
        if !self.is_owed() {
            self.owe();
        }
    }

    /// Owes the app a frame as [`Self::owe`] does, and no longer takes what the screen shows for the app's, so that an
    /// equal one is drawn.
    pub fn owe_afresh(&mut self) {
        self.frame = None;
        self.owe();
    }

    /// Whether the screen shows `frame` already, which then is owed no longer.
    pub fn shows_already(&mut self, frame: &Frame) -> bool {
        let shows = self.frame.as_ref() == Some(frame);
        if shows {
            self.owed = Owed::Nothing;
        }
        shows
    }

    /// Notes that `frame` was drawn, and `presented`, so that none is owed, or not, so that it is: when its commands
    /// were handed over, only until several frames fail in a row, since each draw may fail again and wake the host for
    /// the next.
    pub fn drawn(&mut self, frame: Frame, presented: Result<(), HandedOver>) {
        (self.frame, self.owed) = match presented {
            Ok(()) => (Some(frame), Owed::Nothing),
            Err(HandedOver::Nothing) => (None, Owed::FrameWhateverFailed),
            Err(HandedOver::Commands) => (None, Owed::FrameUntilSeveralFail),
        };
    }

    /// Notes that the graphics card failed frames, after which the host does as `after` says.
    pub fn frames_failed(&mut self, after: AfterFailedFrames) {
        self.frame = None;
        self.owed = match (self.owed, after) {
            (Owed::FrameWhateverFailed, _) => Owed::FrameWhateverFailed,
            (_, AfterFailedFrames::DrawAgain) => Owed::FrameUntilSeveralFail,
            (_, AfterFailedFrames::WaitForTheApp) => Owed::Nothing,
        };
    }
}
