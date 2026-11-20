use host_contract::{Frame, HostState};

use super::NotebookApp;

impl NotebookApp {
    /// The last frame drawn, to draw again as it was, while the blocks of a place far from those loaded are read and
    /// no laid out block reaches into the viewport (ADR 0013); `None` when the frame is drawn as usual, as it is when
    /// the last one was drawn for another size or scale of the app area.
    pub(super) fn frame_kept_while_far_place_is_read(&self, state: HostState) -> Option<Frame> {
        let view = self.view.as_ref()?;
        let far_place_is_read = self.far_read_top_in_note.is_some();
        if !far_place_is_read || !view.blocks_in_viewport().is_empty() {
            return None;
        }
        self.last_frame
            .as_ref()
            .filter(|last| last.size == state.area.size && last.scale == state.area.scale)
            .cloned()
    }
}
