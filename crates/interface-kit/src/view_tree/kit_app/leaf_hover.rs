use std::rc::Rc;

use geometry::Point;
use host_contract::{HostTime, PointerEvent, PointerKind, PointerPhase};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf::Leaf;

pub(super) struct HoveredLeaf<A> {
    leaf: Rc<dyn Leaf<A>>,
    leaf_place: Point,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn hover_leaf(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
        taken_by_wrapped: bool,
    ) -> bool {
        if pointer.kind != PointerKind::Mouse {
            return false;
        }
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {}
            PointerPhase::Leave | PointerPhase::Cancel => {
                return self.leave_hovered_leaf(pointer, time);
            }
            PointerPhase::Down | PointerPhase::Up => return false,
        }
        if self.a_press_is_held(pointer) {
            return false;
        }
        let under = self
            .tree
            .leaf_hovered_at(pointer.position)
            .filter(|(leaf, _)| !taken_by_wrapped && leaf.takes_pointer());
        let still_over_hovered = self.hovered_leaf.as_ref().is_some_and(|hover| {
            under
                .as_ref()
                .is_some_and(|(leaf, _)| is_same_leaf(leaf, &hover.leaf))
        });
        if !still_over_hovered {
            self.leave_hovered_leaf(pointer, time);
        }
        let Some((leaf, leaf_place)) = under else {
            return false;
        };
        let taken = self.pointer_to_leaf(&leaf, leaf_place, pointer, time);
        self.hovered_leaf = Some(HoveredLeaf { leaf, leaf_place });
        taken
    }

    fn leave_hovered_leaf(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        let Some(hover) = self.hovered_leaf.take() else {
            return false;
        };
        let left = PointerEvent {
            phase: PointerPhase::Leave,
            button: None,
            ..*pointer
        };
        self.pointer_to_leaf(&hover.leaf, hover.leaf_place, &left, time)
    }
}

pub(super) fn is_same_leaf<A>(leaf: &Rc<dyn Leaf<A>>, other: &Rc<dyn Leaf<A>>) -> bool {
    Rc::as_ptr(leaf).cast::<()>() == Rc::as_ptr(other).cast::<()>()
}
