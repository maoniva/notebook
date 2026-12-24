use host_contract::AppArea;

use part_timing::time_part;

use crate::keyboard_focus::FocusCause;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::timed_parts::START_FOCUS;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn with_focus_started_if_described(mut self) -> Self {
        self.start_focus_when_first_described();
        self
    }

    pub(super) fn lay_out_and_start_focus(&mut self, area: AppArea) {
        self.lay_out(area.size, area.scale.0);
        time_part(START_FOCUS, || self.start_focus_when_first_described());
        self.scroll_to_moved_focus(area);
    }

    pub(super) fn focus_overlays_just_opened(&mut self) {
        let open_now = self
            .overlays_mounted
            .open_overlays_focused_at_start(&self.tree);
        let control_of_just_opened = self
            .focus_way_into_overlays
            .note_open_overlays_and_give_control_of_just_opened(&open_now);
        if let Some(control) = control_of_just_opened {
            self.focus.move_to(control, FocusCause::App);
            self.note_focus_way_into_overlays();
        }
    }

    fn start_focus_when_first_described(&mut self) {
        if self.focus.focused_at_start().is_some() {
            return;
        }
        if let Some(control) = self.tree.focused_at_start() {
            self.focus.start_on(control);
        }
    }
}
