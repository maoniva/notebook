use geometry::Point;
use host_contract::HitKind;

use crate::view_tree::node::Node;
use crate::view_tree::view::SecondaryPresses;

/// The views that take the pointer: every one, or all but the leaves that do, the views that follow it, or those that pass
/// secondary presses on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PointerTakers {
    WithPointerLeaves,
    WithoutPointerLeaves,
    PassingFollowers,
    PassingSecondaryPresses,
}

enum PointerGoesTo<'tree, A> {
    View(&'tree Node<A>),
    WhatLiesUnder,
}

impl<A: Clone + 'static> Node<A> {
    pub(in crate::view_tree) fn takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_is_taken_at(point, PointerTakers::WithPointerLeaves)
    }

    pub(in crate::view_tree) fn takes_pointer_at_but_for_pointer_leaves(
        &self,
        point: Point,
    ) -> bool {
        self.pointer_is_taken_at(point, PointerTakers::WithoutPointerLeaves)
    }

    pub(in crate::view_tree) fn takes_secondary_press_at(&self, point: Point) -> bool {
        self.pointer_is_taken_at(point, PointerTakers::PassingSecondaryPresses)
    }

    fn pointer_is_taken_at(&self, point: Point, takers: PointerTakers) -> bool {
        matches!(
            self.pointer_goes_to(point, takers),
            Some(PointerGoesTo::View(_))
        )
    }

    pub(super) fn topmost_taker_at(&self, point: Point, takers: PointerTakers) -> Option<&Self> {
        if !self.rect.contains(point) {
            return None;
        }
        let inside = self.children.iter().rev().find_map(|child| {
            match child.pointer_goes_to(point, takers) {
                Some(PointerGoesTo::View(taker)) => Some(taker),
                Some(PointerGoesTo::WhatLiesUnder) | None => None,
            }
        });
        Some(inside.unwrap_or(self))
    }

    fn pointer_goes_to(&self, point: Point, takers: PointerTakers) -> Option<PointerGoesTo<'_, A>> {
        if !self.rect.contains(point)
            || self.reach.is_out_of_reach()
            || takers == PointerTakers::PassingFollowers && self.on_pointer.is_some()
            || takers == PointerTakers::PassingSecondaryPresses
                && self.press_taking.secondary_presses == SecondaryPresses::PassedOn
        {
            return None;
        }
        if self.hit.kind == Some(HitKind::Background) {
            return Some(PointerGoesTo::WhatLiesUnder);
        }
        let inside =
            (self.children.iter().rev()).find_map(|child| child.pointer_goes_to(point, takers));
        if inside.is_some() {
            return inside;
        }
        (self.hit.kind.is_some()
            || self.takes_presses_itself()
            || (takers != PointerTakers::WithoutPointerLeaves && self.has_pointer_leaf()))
        .then_some(PointerGoesTo::View(self))
    }

    pub(super) fn takes_presses(&self) -> bool {
        self.takes_presses_itself() || self.has_pointer_leaf()
    }

    fn takes_presses_itself(&self) -> bool {
        self.press.is_some()
            || self.on_pointer.is_some()
            || self.gestures.is_some()
            || self.leaf.as_ref().is_some_and(|leaf| leaf.takes_focus())
    }

    fn has_pointer_leaf(&self) -> bool {
        self.leaf.as_ref().is_some_and(|leaf| leaf.takes_pointer())
    }
}
