use host_contract::{AppArea, HostEvent};

use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::event_kinds::is_press_or_scroll;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn lay_out_and_follow_focus_after(&mut self, event: &HostEvent, area: AppArea) {
        self.lay_out_and_start_focus(area);
        if is_press_or_scroll(event) {
            self.focus.take_scroll_wanted();
        }
        self.scroll_to_moved_focus(area);
    }

    pub(super) fn scroll_to_moved_focus(&mut self, area: AppArea) {
        if !self.focus.take_scroll_wanted() {
            return;
        }
        while self.scroll_to_focused_control() {
            self.lay_out(area.size, area.scale.0);
        }
    }

    fn scroll_to_focused_control(&self) -> bool {
        let focused = self.focus.focused();
        let stops = || KeyboardFocus::stops(&self.describe_tree_and_overlays());
        (self.open_overlays_of_views().into_iter().rev())
            .chain(std::iter::once(&self.tree))
            .find_map(|views| views.scroll_to_control(focused, &stops))
            .is_some_and(|scrolled| scrolled.moved)
    }
}
