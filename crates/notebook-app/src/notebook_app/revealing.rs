use geometry::{whole_pixels_at_most, whole_pixels_at_most_from_zero, whole_pixels_covering};
use host_contract::{HostState, ScrollerMove};
use notebook_model::TextPosition;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn reveal(&mut self, position: TextPosition) {
        let Some((caret_top, caret_bottom)) = self.caret_extent(position) else {
            return;
        };
        let seen_height = self.height_seen_above_keyboard();
        let covered_top = self.host_state.map_or(0, |state| {
            u64::from(whole_pixels_covering(state.area.covered.top))
        });
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let viewport_offset = view.viewport_offset();
        let revealed_offset = if caret_top < viewport_offset + covered_top {
            caret_top.saturating_sub(covered_top)
        } else if caret_bottom > viewport_offset + seen_height {
            caret_bottom.saturating_sub(seen_height)
        } else {
            return;
        };
        view.scroll_to(revealed_offset);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move = Some(ScrollerMove::Animate);
        }
    }

    pub(super) fn follow_keyboard(&mut self, before: Option<HostState>, state: HostState) {
        if before.map(|before| before.area.keyboard) == Some(state.area.keyboard) {
            return;
        }
        let keyboard_room = state.area.keyboard.map_or(0, |_| {
            whole_pixels_covering(keyboard_covered_height(state))
                + self.toolbar_reach_below_caret(state)
        });
        self.keyboard_room = keyboard_room;
        let notebook_is_dragged = self.notebook_is_dragged();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        view.set_margins_held(state.area.keyboard.is_some());
        view.set_room_below_last_note(keyboard_room);
        if !keyboard_rose(before, state) || notebook_is_dragged {
            return;
        }
        let viewport = view.viewport_offset()..view.viewport_bottom();
        let Some(head) = self.model.selection().map(|selection| selection.head) else {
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
        let placed = self.view.as_ref()?.placed(position.block).copied()?;
        let caret = self.layouts.get(&position.block)?.caret_rect(position);
        let caret_top = placed.block_top + whole_pixels_at_most_from_zero(caret.origin.y);
        Some((
            caret_top,
            caret_top + whole_pixels_at_most_from_zero(caret.size.height),
        ))
    }
}

fn keyboard_covered_height(state: HostState) -> f32 {
    state
        .area
        .keyboard
        .map_or(0.0, |keyboard| state.area.size.height - keyboard.origin.y)
}

fn keyboard_rose(before: Option<HostState>, state: HostState) -> bool {
    before.is_none_or(|before| keyboard_covered_height(state) > keyboard_covered_height(before))
}
