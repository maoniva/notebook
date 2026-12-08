use geometry::Point;

use crate::view_tree::node::Node;
use crate::view_tree::panned_panes::PanesParts;

impl<A: Clone + 'static> Node<A> {
    /// The topmost panes view panned by a finger whose rectangle holds `point`.
    pub fn panned_panes_at(&self, point: Point) -> Option<PanesParts<A>> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.panned_panes_at(point))
            .or_else(|| self.panes.clone())
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The place among the children of the topmost child that holds no wrapped control and holds a panes view panned by
    /// a finger at `point`.
    pub fn topmost_view_child_panned_by_finger_at(&self, point: Point) -> Option<usize> {
        self.children.iter().rposition(|child| {
            !child.holds_wrapped()
                && child
                    .panned_panes_at(point)
                    .is_some_and(|parts| parts.finger_pan.is_some())
        })
    }
}
