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

    /// Whether the topmost panes view whose rectangle holds `point` is leaving the pane under it.
    pub fn panes_are_leaving(&self, point: Point) -> bool {
        self.leaving_at(point).unwrap_or(false)
    }

    fn leaving_at(&self, point: Point) -> Option<bool> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.leaving_at(point))
            .or_else(|| {
                let place = self.panes.as_ref()?.place;
                Some(place.are_leaving_what_lies(point.x - self.rect.origin.x))
            })
    }
}
