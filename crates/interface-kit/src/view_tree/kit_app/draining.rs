use host_contract::{HostRequest, HostTime};

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn take_requests_of_leaves_and_scrollers(&mut self) {
        let mut requests = Vec::new();
        let mut wake = None;
        self.overlays_mounted
            .visit_tree_and_mounted(&self.tree, &mut |views| {
                views.drain_leaves(&mut requests, &mut self.requests);
            });
        self.tree.drain_scrollers(&mut requests, &mut wake);
        put_removed_scrollers_first(&mut requests);
        for request in requests {
            match request {
                HostRequest::Frame => self.want_frame(),
                HostRequest::WakeAt(at) => {
                    wake = Some(wake.map_or(at, |earlier: HostTime| earlier.min(at)));
                }
                request => self.requests.request(request),
            }
        }
        if let Some(at) = wake {
            self.requests.request(HostRequest::WakeAt(at));
        }
    }
}

fn put_removed_scrollers_first(requests: &mut [HostRequest]) {
    requests.sort_by_key(|request| !matches!(request, HostRequest::RemoveScroller(_)));
}
