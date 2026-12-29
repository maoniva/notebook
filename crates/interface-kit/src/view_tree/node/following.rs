use std::rc::Rc;

use geometry::Point;

use crate::view_tree::node::Node;
use crate::view_tree::view::OnPointer;

impl<A: Clone + 'static> Node<A> {
    /// What the view following the pointer that a press at `point` goes to sends: the topmost view under it that takes
    /// the pointer there, if it follows the pointer.
    pub fn follower_at(&self, point: Point) -> Option<OnPointer<A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return None;
        }
        if let Some(topmost) = self
            .children
            .iter()
            .rev()
            .find(|child| child.takes_pointer_at(point))
        {
            return topmost.follower_at(point);
        }
        self.on_pointer.clone()
    }

    /// Adds every view following the pointer whose rectangle holds `point`, by its path, in tree order.
    pub fn followers_under(&self, point: Point, followers: &mut Vec<(u64, OnPointer<A>)>) {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return;
        }
        if let Some(on_pointer) = &self.on_pointer {
            followers.push((self.path, Rc::clone(on_pointer)));
        }
        for child in &self.children {
            child.followers_under(point, followers);
        }
    }
}
