use host_contract::{HostEvent, HostEventKind, ScrollerName};

use crate::view_tree::dragging::{BegunDrag, HoldingDrag};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::ScrollerPull;
use crate::view_tree::view::Drag;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_pull_of_a_scroller(&mut self, event: &HostEvent) {
        let HostEventKind::ScrollerMoved { scroller, .. } = event.kind else {
            return;
        };
        self.let_go_of_drag_whose_handle_is_gone();
        let Some((drag, pull)) = self.pull_of_scroller(scroller) else {
            return;
        };
        match pull {
            ScrollerPull::Scrolls | ScrollerPull::NotYetMoved { .. } => {}
            ScrollerPull::Began { distance, .. } => {
                if self.dragging.is_none() {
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

    fn take_drag_of_pull(&mut self, scroller: ScrollerName) -> Option<HoldingDrag<A>> {
        match (self.dragging).take_if(|dragging| dragging.is_pull_of(scroller))? {
            BegunDrag::Holding(drag) => Some(drag),
            BegunDrag::Waiting(_) => None,
        }
    }

    fn pull_of_scroller(&self, scroller: ScrollerName) -> Option<(&Drag<A>, ScrollerPull)> {
        self.open_overlays_of_views()
            .into_iter()
            .find_map(|overlay| overlay.pull_of_scroller(scroller))
            .or_else(|| self.tree.pull_of_scroller(scroller))
    }
}
