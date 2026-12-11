use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::node::Node;
use crate::view_tree::view::SecondaryPresses;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerTakers {
    WithPointerLeaves,
    WithoutPointerLeaves,
    PassingFollowers,
    PassingSecondaryPresses,
}

impl<A: Clone + 'static> Node<A> {
    pub(in crate::view_tree) fn takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::WithPointerLeaves) == Some(true)
    }

    pub(in crate::view_tree) fn takes_pointer_at_but_for_pointer_leaves(
        &self,
        point: Point,
    ) -> bool {
        self.pointer_taken_at(point, PointerTakers::WithoutPointerLeaves) == Some(true)
    }

    pub(in crate::view_tree) fn takes_hover_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::PassingFollowers) == Some(true)
    }

    pub(in crate::view_tree) fn takes_secondary_press_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::PassingSecondaryPresses) == Some(true)
    }

    fn pointer_taken_at(&self, point: Point, takers: PointerTakers) -> Option<bool> {
        if !self.rect.contains(point)
            || self.is_hidden()
            || takers == PointerTakers::PassingFollowers && self.on_pointer.is_some()
            || takers == PointerTakers::PassingSecondaryPresses
                && self.press_taking.secondary_presses == SecondaryPresses::PassedOn
        {
            return None;
        }
        if self.hit_kind == Some(HitKind::Background) {
            return Some(false);
        }
        if let Some(taken) = self
            .children
            .iter()
            .rev()
            .find_map(|child| child.pointer_taken_at(point, takers))
        {
            return Some(taken);
        }
        (self.press.is_some()
            || self.on_pointer.is_some()
            || self.hit_kind.is_some()
            || self.leaf.as_ref().is_some_and(|leaf| {
                leaf.takes_focus()
                    || (takers != PointerTakers::WithoutPointerLeaves && leaf.takes_pointer())
            }))
        .then_some(true)
    }
}
