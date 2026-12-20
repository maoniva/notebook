use geometry::{Scale, Size};
use host_contract::{AppArea, HostState};

use super::NotebookShell;

#[derive(Clone, Debug, Default)]
pub(super) struct KeptFrame {
    last_drawn: Option<(Size, Scale)>,
    pub(super) bringing_in_far_place: bool,
    last_was_kept: bool,
}

impl KeptFrame {
    pub(super) const fn drawn(&mut self, area: AppArea) {
        self.last_drawn = Some((area.size, area.scale));
        self.last_was_kept = false;
        self.bringing_in_far_place = false;
    }
}

impl NotebookShell {
    /// Whether the last frame drawn was the one before it, kept as it was while the blocks of a far place were
    /// brought in (ADR 0013).
    ///
    /// The kit's app reads it to hand the host the last frame again; a kept frame looks like any other, so this is
    /// also how a program measuring scrolling tells it apart.
    #[must_use]
    pub const fn drawn_frame_kept(&self) -> bool {
        self.kept_frame.last_was_kept
    }

    pub(super) fn keep_frame_while_far_place_is_brought_in(&mut self, state: &HostState) -> bool {
        if !self.kept_frame.bringing_in_far_place || self.paper_in_place_of_blocks() == 0 {
            self.kept_frame.last_was_kept = false;
            return false;
        }
        self.kept_frame.last_was_kept = self
            .kept_frame
            .last_drawn
            .is_some_and(|(size, scale)| size == state.area.size && scale == state.area.scale);
        self.kept_frame.last_was_kept
    }
}
