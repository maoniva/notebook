use host_contract::HostTime;
use notebook_drawing::NotesShift;

use super::NotebookShell;

const LOAD_AROUND_VIEWPORT: &str = "load_around_viewport";
const PLACE_NOTE_LIST: &str = "place_note_list";

impl NotebookShell {
    pub(super) fn advance_to(&mut self, time: HostTime) {
        self.follow_settings_changed_since_the_last_frame();
        self.advance_sidebars(time);
        self.advance_chrome(time);
        self.ask_for_window_chrome_opacity();
        self.advance_notebook_view_scrolling(time);
        self.ease_text(time);
        self.scroll_while_selecting(time);
        part_timing::time_step(LOAD_AROUND_VIEWPORT, || self.load_around_viewport(time));
        let _ = self.follow_pointer_with_selection_head(time);
        self.keep_scrolling_while_selecting();
        self.place_notebook_view_scrolling();
        part_timing::time_step(PLACE_NOTE_LIST, || self.advance_note_list(time));
        let state = &self.started_state();
        if self.keep_frame_while_far_place_is_brought_in(state) {
            return;
        }
        let shift = NotesShift::of(self.bounced_picture(state));
        self.advance_list_drag(time);
        self.follow_shown_blocks_with_input_text(shift);
        self.advance_new_note_control(state, time, shift);
        self.place_new_note_pull(state);
        self.place_toolbar_for_frame(state, shift);
        self.place_spelling_bar_for_frame(state, shift);
        self.place_info_sidebar_for_frame(state, time);
        self.wakes.caret_blink = self
            .caret_to_draw()
            .and_then(|_| self.caret_blink.next_change(time));
    }
}
