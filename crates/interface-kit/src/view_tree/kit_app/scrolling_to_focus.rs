use host_contract::AppArea;

use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// Scrolls the scroll views around the control the focus moved to with no press, as
    /// [`crate::view_tree::node::Node::scroll_to_control`] says, once the views are laid out, and lays them out again
    /// where that moved one.
    pub(super) fn scroll_to_moved_focus(&mut self, area: AppArea) {
        if !self.focus.take_move_with_no_press() {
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
