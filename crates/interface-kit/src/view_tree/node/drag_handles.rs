use geometry::Point;
use host_contract::ScrollerName;

use crate::animation::Animated;
use crate::view_tree::node::Node;
use crate::view_tree::node::scrolling::NodeScroller;
use crate::view_tree::view::{Drag, DragStart};

impl<A: Clone + 'static> Node<A> {
    /// Whether a view of the tree is a handle for a drag of `value` now.
    pub fn holds_drag_of(&self, value: Animated) -> bool {
        self.motion
            .drag
            .as_ref()
            .is_some_and(|drag| drag.value.is(value) && drag.can_be_dragged_now())
            || self.children.iter().any(|child| child.holds_drag_of(value))
    }

    /// The drag of the topmost view under `point` that is a handle for one a pointer can begin now: the children from
    /// the last, then this view.
    pub fn drag_at(&self, point: Point) -> Option<&Drag<A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        self.children_down_to_a_gesture_at(point)
            .find_map(|child| child.drag_at(point))
            .or_else(|| (self.motion.drag.as_ref()).filter(|drag| self.lets_a_pointer_begin(drag)))
    }

    pub(super) fn lets_a_pointer_begin(&self, drag: &Drag<A>) -> bool {
        let lies_ready =
            (self.scroller.as_ref()).is_some_and(NodeScroller::is_at_start_of_app_scrolling);
        (!drag.start.is_pull() || lies_ready) && drag.can_be_dragged_now()
    }

    pub(super) fn is_held_from_a_press(&self) -> bool {
        (self.motion.drag.as_ref())
            .is_some_and(|drag| drag.start == DragStart::OnPress && drag.can_be_dragged_now())
    }

    pub(super) fn hands_on_a_pull(&self) -> bool {
        (self.motion.drag.as_ref())
            .is_some_and(|drag| drag.start.is_pull() && drag.can_be_dragged_now())
    }

    /// The drag that the scroll view of the host's scroller `name` hands a pull on to, and the scroll view's scroller.
    pub fn drag_and_scroller_of_pull(
        &self,
        name: ScrollerName,
    ) -> Option<(&Drag<A>, &NodeScroller)> {
        if self.holds.only_plain_views {
            return None;
        }
        if let (Some(scroller), Some(drag)) = (&self.scroller, &self.motion.drag)
            && scroller.is_named(name)
            && self.hands_on_a_pull()
        {
            return Some((drag, scroller));
        }
        (self.children.iter()).find_map(|child| child.drag_and_scroller_of_pull(name))
    }
}
