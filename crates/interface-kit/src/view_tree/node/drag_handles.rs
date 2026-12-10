use geometry::Point;

use crate::animation::Animated;
use crate::view_tree::node::Node;
use crate::view_tree::view::Drag;

impl<A: Clone + 'static> Node<A> {
    /// Whether a view of the tree is a handle for a drag of `value`.
    pub fn holds_drag_of(&self, value: Animated) -> bool {
        self.motion
            .drag
            .as_ref()
            .is_some_and(|drag| drag.value.is(value))
            || self.children.iter().any(|child| child.holds_drag_of(value))
    }

    /// The drag of the topmost view under `point` that is a handle for one: the children from the last, then this
    /// view.
    pub fn drag_at(&self, point: Point) -> Option<&Drag<A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.drag_at(point))
            .or(self.motion.drag.as_ref())
    }
}
