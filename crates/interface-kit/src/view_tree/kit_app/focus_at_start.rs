use host_contract::AppArea;

use part_timing::time_part;

use crate::describing::ControlId;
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
    }

    pub(super) fn focus_overlays_just_opened(&mut self) {
        let open_now = self.open_overlays_focused_at_start();
        let just_opened = open_now
            .iter()
            .rev()
            .find(|(path, _)| {
                !self
                    .focus_way_into_overlays
                    .overlays_focused_as_opened
                    .contains(path)
            })
            .map(|(_, control)| *control);
        self.focus_way_into_overlays.overlays_focused_as_opened =
            open_now.into_iter().map(|(path, _)| path).collect();
        if let Some(control) = just_opened {
            self.focus.move_to(control, FocusCause::App);
            self.note_focus_way_into_overlays();
        }
    }

    fn open_overlays_focused_at_start(&self) -> Vec<(u64, ControlId)> {
        self.open_overlays_of_views()
            .into_iter()
            .filter_map(|overlay| Some((overlay.path(), overlay.focused_at_start()?)))
            .collect()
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
