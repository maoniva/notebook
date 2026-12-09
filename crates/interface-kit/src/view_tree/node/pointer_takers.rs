use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::node::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerTakers {
    WithLeaves,
    ViewsAlone,
}

impl<A: Clone + 'static> Node<A> {
    pub(in crate::view_tree) fn takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::WithLeaves) == Some(true)
    }

    pub(in crate::view_tree) fn view_but_a_leaf_takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::ViewsAlone) == Some(true)
    }

    fn pointer_taken_at(&self, point: Point, counted: PointerTakers) -> Option<bool> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        if self.hit_kind == Some(HitKind::Background) {
            return Some(false);
        }
        if let Some(taken) = self
            .children
            .iter()
            .rev()
            .find_map(|child| child.pointer_taken_at(point, counted))
        {
            return Some(taken);
        }
        (self.press.is_some()
            || self.on_pointer.is_some()
            || self.hit_kind.is_some()
            || self.wrapped.as_ref().is_some_and(|wrapped| {
                wrapped.hit_kind(self.in_own_coordinates(point)) != HitKind::Background
            })
            || self.leaf.as_ref().is_some_and(|leaf| {
                leaf.takes_focus() || counted == PointerTakers::WithLeaves && leaf.takes_pointer()
            }))
        .then_some(true)
    }
}
