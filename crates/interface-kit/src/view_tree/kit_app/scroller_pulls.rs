use host_contract::{HostEvent, HostEventKind, ScrollerName};

use crate::view_tree::dragging::{BegunDrag, HoldingDrag};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::{NodeScroller, ScrollerPull};
use crate::view_tree::view::Drag;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_pull_of_a_scroller(&mut self, event: &HostEvent) {
        let HostEventKind::ScrollerMoved { scroller, .. } = event.kind else {
            return;
        };
        self.let_go_of_drag_whose_handle_is_gone();
        if self.a_modal_overlay_is_open()
            && let Some(drag) = self.take_drag_of_pull(scroller)
        {
            drag.cancel();
        }
        let Some((drag, node_scroller)) = self.drag_and_scroller_of_pull(scroller) else {
            return;
        };
        match node_scroller.pull() {
            ScrollerPull::Scrolls | ScrollerPull::NotYetMoved { .. } => {}
            ScrollerPull::Began { distance, .. } => {
                if self.dragging.is_some() || self.a_modal_overlay_is_open() {
                    node_scroller.go_on_with_no_drag();
                } else {
                    let begun = HoldingDrag::of_pull(drag, scroller, distance, event.time);
                    self.dragging = Some(BegunDrag::Holding(begun));
                }
            }
            ScrollerPull::GoesOn { distance, .. } => {
                if let Some(mut drag) = self.take_drag_of_pull(scroller) {
                    drag.follow_distance(distance, event.time);
                    self.dragging = Some(BegunDrag::Holding(drag));
                }
            }
            ScrollerPull::LetGo { distance, .. } => {
                if let Some(mut drag) = self.take_drag_of_pull(scroller) {
                    drag.follow_to_letting_go(distance, event.time);
                    self.release_drag(drag);
                }
            }
        }
    }

    /// Whether the topmost open overlay is a leaf that keeps every event from the views under it, as a dialog does.
    #[must_use]
    pub fn a_modal_overlay_is_open(&self) -> bool {
        (self.tree.open_overlay_leaf()).is_some_and(|(leaf, _)| leaf.is_modal())
    }

    fn take_drag_of_pull(&mut self, scroller: ScrollerName) -> Option<HoldingDrag<A>> {
        match (self.dragging).take_if(|dragging| dragging.is_pull_of(scroller))? {
            BegunDrag::Holding(drag) => Some(drag),
            BegunDrag::Waiting(_) => None,
        }
    }

    fn drag_and_scroller_of_pull(
        &self,
        scroller: ScrollerName,
    ) -> Option<(&Drag<A>, &NodeScroller)> {
        self.open_overlays_of_views()
            .into_iter()
            .find_map(|overlay| overlay.drag_and_scroller_of_pull(scroller))
            .or_else(|| self.tree.drag_and_scroller_of_pull(scroller))
    }
}
