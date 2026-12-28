use host_contract::{HostRequest, HostTime};

use crate::view_tree::leaf_context::KitRequests;
use crate::view_tree::node::Node;

impl<A: Clone + 'static> Node<A> {
    /// Moves every leaf that is shown on to `time`, before a frame is drawn.
    pub fn advance_leaves(&self, time: HostTime) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(leaf) = self
            .leaf
            .as_ref()
            .filter(|_| !self.is_hidden_until_its_row_is_hovered())
        {
            leaf.advance(time);
        }
        for child in &self.children {
            child.advance_leaves(time);
        }
    }

    /// Moves the leaves' requests onto `requests`, and keeps in `kit_requests` which leaf drained each service, so its
    /// reply goes back to it.
    pub fn drain_leaves(&self, requests: &mut Vec<HostRequest>, kit_requests: &mut KitRequests<A>) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(leaf) = self
            .leaf
            .as_ref()
            .filter(|_| !self.is_hidden_until_its_row_is_hovered())
        {
            leaf.ask_unprompted(&mut |service| {
                kit_requests.ask_for(leaf, self.drawn_place, service)
            });
            let first_new = requests.len();
            leaf.drain_requests(requests);
            kit_requests.drained_by(leaf, self.drawn_place, &requests[first_new..]);
        }
        for child in &self.children {
            child.drain_leaves(requests, kit_requests);
        }
    }
}
