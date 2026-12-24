use host_contract::AppArea;

use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::UNLIMITED_SIGHT;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn lay_out_and_follow_focus(&mut self, area: AppArea) {
        self.lay_out_and_start_focus(area);
        self.scroll_to_moved_focus(area);
        self.let_go_of_drag_whose_handle_is_gone();
        self.follow_text_input();
        self.tell_followers_of_views();
        self.scroll_to_focus_moved_by_followers(area);
    }

    pub(super) fn scroll_to_moved_focus(&mut self, area: AppArea) {
        if !self.focus.take_scroll_to_focus_wanted() {
            return;
        }
        while self.scroll_to_focused_control() {
            self.lay_out(area.size, area.scale.0);
        }
    }

    pub(super) fn scroll_to_focus_moved_by_followers(&mut self, area: AppArea) {
        if self.focus.scroll_to_focus_wanted() {
            self.want_frame();
            self.scroll_to_moved_focus(area);
            self.follow_text_input();
        }
    }

    fn scroll_to_focused_control(&self) -> bool {
        let focused = self.focus.focused();
        let stops = || KeyboardFocus::stops(&self.describe_tree_and_overlays());
        (self.open_overlays_of_views().into_iter().rev())
            .chain(std::iter::once(&self.tree))
            .find_map(|views| views.scroll_to_control(focused, UNLIMITED_SIGHT, &stops))
            .is_some_and(|scrolled| scrolled.moved)
    }
}
