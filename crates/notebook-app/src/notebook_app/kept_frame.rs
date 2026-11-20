use host_contract::{Frame, HostState};

use super::NotebookApp;

impl NotebookApp {
    /// Whether the last frame drawn was the one before it, kept as it was while the blocks of a far place were brought in.
    ///
    /// A kept frame looks like any other, so this is how a program measuring scrolling tells it apart.
    #[must_use]
    pub const fn drawn_frame_kept(&self) -> bool {
        self.drawn_frame_kept
    }

    /// The last frame drawn, to draw again as it was, while the blocks of a place far from those loaded are brought
    /// in and the frame would draw paper in place of blocks (ADR 0013); `None` when the frame is drawn as usual, as it
    /// is when the last one was drawn for another size or scale of the app area.
    pub(super) fn frame_kept_while_far_place_is_brought_in(
        &self,
        state: HostState,
    ) -> Option<Frame> {
        if !self.bringing_in_far_place || self.paper_in_place_of_blocks() == 0 {
            return None;
        }
        self.last_frame
            .as_ref()
            .filter(|last| last.size == state.area.size && last.scale == state.area.scale)
            .cloned()
    }
}
