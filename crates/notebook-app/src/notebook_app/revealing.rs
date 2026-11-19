use geometry::{whole_pixels_at_most, whole_pixels_covering};
use host_contract::{HostState, ScrollReason};
use notebook_model::TextPosition;

use super::NotebookApp;

impl NotebookApp {
    /// Moves the viewport as little as it must for the caret at `position` to show, clear above an on-screen keyboard
    /// by the room the toolbar takes under a caret.
    pub(super) fn reveal(&mut self, position: TextPosition) {
        let Some((caret_top, caret_bottom)) = self.caret_extent(position) else {
            return;
        };
        let seen_height = self.height_seen_above_keyboard();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let viewport_offset = view.viewport_offset();
        let revealed_offset = if caret_top < viewport_offset {
            caret_top
        } else if caret_bottom > viewport_offset + seen_height {
            caret_bottom.saturating_sub(seen_height)
        } else {
            return;
        };
        view.scroll_to(revealed_offset);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move_reason = Some(ScrollReason::Reveal);
        }
    }

    /// Follows an on-screen keyboard that rose, fell or moved since `before`: keeps room below the last note for
    /// the caret to clear it, and reveals the caret above it when the caret was in the viewport.
    pub(super) fn follow_keyboard(&mut self, before: Option<HostState>, state: HostState) {
        if before.map(|before| before.area.keyboard) == Some(state.area.keyboard) {
            return;
        }
        let keyboard_room = state.area.keyboard.map_or(0, |keyboard| {
            let covered = state.area.size.height - keyboard.origin.y;
            whole_pixels_covering(covered) + self.toolbar_reach_below_caret(state)
        });
        self.keyboard_room = keyboard_room;
        let room = self.room_below_last_note();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        view.set_room_below_last_note(room);
        let viewport = view.viewport_offset()..view.viewport_bottom();
        let Some(head) = self.selection.map(|selection| selection.head) else {
            return;
        };
        if self
            .caret_extent(head)
            .is_some_and(|(top, _)| viewport.contains(&top))
        {
            self.reveal(head);
        }
    }

    fn height_seen_above_keyboard(&mut self) -> u64 {
        let Some(state) = self.host_state else {
            return 0;
        };
        let viewport_height = u64::from(self.viewport_height());
        state.area.keyboard.map_or(viewport_height, |keyboard| {
            let keyboard_top = u64::try_from(whole_pixels_at_most(keyboard.origin.y)).unwrap_or(0);
            let reach = u64::from(self.toolbar_reach_below_caret(state));
            keyboard_top.saturating_sub(reach).min(viewport_height)
        })
    }

    fn caret_extent(&self, position: TextPosition) -> Option<(u64, u64)> {
        let placed = self
            .view
            .as_ref()?
            .laid_out_blocks()
            .iter()
            .find(|placed| placed.block == position.block)
            .copied()?;
        let caret = self.layouts.get(&position.block)?.caret_rect(position.offset.get());
        let caret_top = placed.block_top + whole_pixels(caret.origin.y);
        Some((caret_top, caret_top + whole_pixels(caret.size.height)))
    }
}

fn whole_pixels(pixels: f32) -> u64 {
    u64::try_from(whole_pixels_at_most(pixels)).unwrap_or(0)
}
