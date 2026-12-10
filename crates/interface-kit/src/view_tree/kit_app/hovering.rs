use geometry::Point;

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn hover_views(&mut self, point: Option<Point>) {
        self.following.hover_point = point;
        self.tree.set_hovered(point, false);
    }

    pub(super) fn hover_views_shown_under_a_still_pointer(&self) {
        if let Some(point) = self.following.hover_point
            && self.tree.shows_views_unhovered_at(point)
        {
            self.tree.set_hovered(Some(point), false);
        }
    }
}
