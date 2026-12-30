use geometry::{
    Insets, whole_pixels_at_most, whole_pixels_at_most_from_zero, whole_pixels_covering,
};
use host_contract::{HostState, HostTime, ScrollerMove};
use notebook_drawing::BlockLayout;
use notebook_model::{NoteId, TextPosition};
use notebook_store::Direction;
use notebook_view::CoveredEnds;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn reveal(&mut self, position: TextPosition) {
        let Some((caret_top, caret_bottom)) = self.caret_extent(position) else {
            return;
        };
        let seen_height = self
            .host_state
            .clone()
            .map_or(0, |state| self.height_seen_above_keyboard(&state));
        let covered_top = u64::from(self.covered_ends().top);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let viewport_offset = view.viewport_offset();
        let revealed_offset = if caret_top < viewport_offset + covered_top {
            caret_top.saturating_sub(covered_top)
        } else if caret_below_height_seen_above_keyboard(caret_bottom, viewport_offset, seen_height)
        {
            caret_bottom.saturating_sub(seen_height)
        } else {
            return;
        };
        view.scroll_to(revealed_offset);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move = Some(ScrollerMove::Animate);
        }
    }

    pub(super) fn jump_to_note_view(&mut self, note: NoteId) {
        self.load_first_screen_from_start_of(note);
        let covered = self.covered_ends();
        if let Some(view) = self.view.as_mut()
            && let Some(offset) = view.viewport_offset_at_note(note, covered)
        {
            view.scroll_to(offset);
            self.jumped();
            self.notebook_view_scrolling.remember_note_gone_to(note);
        }
    }

    fn load_first_screen_from_start_of(&mut self, note: NoteId) {
        self.lay_out_loaded_blocks_missing_from_the_laid_out_run();
        while self.loaded_blocks_end_within_first_screen_of(note)
            && self.library.failure().is_none()
        {
            self.library
                .read_more(Direction::Forward, self.blocks_per_screen());
            self.wait_for_storage();
        }
    }

    fn loaded_blocks_end_within_first_screen_of(&self, note: NoteId) -> bool {
        let loaded = self.library.loaded_blocks();
        if self.library.reaches_end() || loaded.last().is_none_or(|last| last.note != note) {
            return false;
        }
        let loaded_height: u32 = (loaded.iter().rev())
            .take_while(|note_block| note_block.note == note)
            .filter_map(|note_block| self.layouts.get(&note_block.block.id()))
            .map(BlockLayout::height)
            .sum();
        loaded_height < self.viewport_height()
    }

    fn covered_ends(&self) -> CoveredEnds {
        let covered = self
            .host_state
            .as_ref()
            .map_or_else(Insets::default, |state| state.area.covered);
        CoveredEnds {
            top: whole_pixels_covering(covered.top),
            bottom: whole_pixels_covering(covered.bottom),
        }
    }

    pub(super) fn follow_keyboard(
        &mut self,
        before: Option<&HostState>,
        state: &HostState,
        time: HostTime,
    ) {
        if before.map(|before| before.area.keyboard) == Some(state.area.keyboard) {
            return;
        }
        if before.is_none_or(|before| before.area.keyboard.is_none()) {
            self.put_spelling_menu_off_for_the_keyboard(time);
        }
        self.hold_spelling_menu_while_the_keyboard_moves(time);
        let caret_was_under_keyboard = self.caret_under_keyboard(before);
        let keyboard_room = state.area.keyboard.map_or(0, |_| {
            whole_pixels_covering(keyboard_covered_height(state))
                + self.toolbar_reach_below_caret(state)
        });
        self.keyboard_room = keyboard_room;
        let notebook_is_dragged = self.notebook_is_dragged();
        let room_below_last_note = self.room_below_last_note();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let keyboard_up = state.area.keyboard.is_some();
        self.easing_text
            .follow_keyboard(view, keyboard_up, room_below_last_note, time);
        if !keyboard_rose(before, state) || notebook_is_dragged || caret_was_under_keyboard {
            return;
        }
        let viewport = view.viewport_offset()..view.viewport_bottom();
        let Some(head) = self.model.text_selection().map(|selection| selection.head) else {
            return;
        };
        if self
            .caret_extent(head)
            .is_some_and(|(top, _)| viewport.contains(&top))
        {
            self.reveal(head);
        }
    }

    pub(super) fn follow_sheet(
        &mut self,
        before: Option<&HostState>,
        state: &HostState,
        time: HostTime,
    ) {
        if before.map_or(0, sheet_height) == sheet_height(state) {
            return;
        }
        let room_below_last_note = self.room_below_last_note();
        if let Some(view) = self.view.as_mut() {
            self.easing_text
                .follow_room_below_last_note(view, room_below_last_note, time);
        }
    }

    fn caret_under_keyboard(&mut self, state: Option<&HostState>) -> bool {
        let Some(state) = state.filter(|state| state.area.keyboard.is_some()) else {
            return false;
        };
        let Some(head) = self.model.text_selection().map(|selection| selection.head) else {
            return false;
        };
        let seen_height = self.height_seen_above_keyboard(state);
        let Some((_, caret_bottom)) = self.caret_extent(head) else {
            return false;
        };
        self.view.as_ref().is_some_and(|view| {
            caret_below_height_seen_above_keyboard(
                caret_bottom,
                view.viewport_offset(),
                seen_height,
            )
        })
    }

    fn height_seen_above_keyboard(&mut self, state: &HostState) -> u64 {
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

const fn caret_below_height_seen_above_keyboard(
    caret_bottom: u64,
    viewport_offset: u64,
    seen_height: u64,
) -> bool {
    caret_bottom > viewport_offset + seen_height
}

pub(super) fn sheet_height(state: &HostState) -> u32 {
    state
        .sheet
        .map_or(0, |sheet| whole_pixels_covering(sheet.size.height))
}

fn keyboard_covered_height(state: &HostState) -> f32 {
    state
        .area
        .keyboard
        .map_or(0.0, |keyboard| state.area.size.height - keyboard.origin.y)
}

fn keyboard_rose(before: Option<&HostState>, state: &HostState) -> bool {
    before.is_none_or(|before| keyboard_covered_height(state) > keyboard_covered_height(before))
}
