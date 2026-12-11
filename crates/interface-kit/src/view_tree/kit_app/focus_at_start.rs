use host_contract::AppArea;

use part_timing::time_part;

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
