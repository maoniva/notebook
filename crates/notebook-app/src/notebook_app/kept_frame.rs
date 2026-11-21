use host_contract::{Frame, HostState};

use super::NotebookApp;

#[derive(Debug, Default)]
pub(super) struct KeptFrame {
    last: Option<Frame>,
    pub(super) bringing_in_far_place: bool,
    last_was_kept: bool,
}

impl KeptFrame {
    pub(super) fn drawn(&mut self, frame: Frame) -> Frame {
        self.last = Some(frame.clone());
        self.last_was_kept = false;
        self.bringing_in_far_place = false;
        frame
    }

    pub(super) fn kept(&self) -> Option<&Frame> {
        self.last.as_ref().filter(|_| self.last_was_kept)
    }
}

impl NotebookApp {
    /// Whether the last frame drawn was the one before it, kept as it was while the blocks of a far place were
    /// brought in (ADR 0013).
    ///
    /// A kept frame looks like any other, so this is how a program measuring scrolling tells it apart.
    #[must_use]
    pub const fn drawn_frame_kept(&self) -> bool {
        self.kept_frame.last_was_kept
    }

    pub(super) fn keep_frame_while_far_place_is_brought_in(&mut self, state: HostState) -> bool {
        if !self.kept_frame.bringing_in_far_place || self.paper_in_place_of_blocks() == 0 {
            self.kept_frame.last_was_kept = false;
            return false;
        }
        self.kept_frame.last_was_kept = self
            .kept_frame
            .last
            .as_ref()
            .is_some_and(|last| last.size == state.area.size && last.scale == state.area.scale);
        self.kept_frame.last_was_kept
    }
}
