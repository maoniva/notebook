use geometry::Point;

use crate::view_tree::node::Node;
use crate::view_tree::panned_panes::PanesParts;

impl<A: Clone + 'static> Node<A> {
    /// The topmost panes view panned by a finger whose rectangle holds `point`.
    pub fn panned_panes_at(&self, point: Point) -> Option<PanesParts<A>> {
        self.node_of_panned_panes_at(point)?.panes.clone()
    }

    /// Whether the panes of [`Self::panned_panes_at`] are away from the pane they rest on or head for, and `point` lies
    /// on another. False where there are no such panes.
    pub fn panes_are_leaving(&self, point: Point) -> bool {
        self.node_of_panned_panes_at(point).is_some_and(|node| {
            let x_in_the_panes = point.x - node.rect.origin.x;
            (node.panes.as_ref())
                .is_some_and(|parts| parts.place.are_leaving_the_pane_at(x_in_the_panes))
        })
    }

    fn node_of_panned_panes_at(&self, point: Point) -> Option<&Self> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.node_of_panned_panes_at(point))
            .or_else(|| self.panes.is_some().then_some(self))
    }
}
