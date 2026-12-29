use geometry::Point;

use crate::view_tree::node::Node;
use crate::view_tree::panned_panes::PanesParts;

impl<A: Clone + 'static> Node<A> {
    /// The topmost panes view panned by a finger whose rectangle holds `point`.
    pub fn panned_panes_at(&self, point: Point) -> Option<PanesParts<A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.panned_panes_at(point))
            .or_else(|| self.panes.clone())
    }
}
