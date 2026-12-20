use geometry::Point;

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn hover_views(&self, point: Option<Point>) {
        self.tree.set_hovered(point, false);
    }
}
