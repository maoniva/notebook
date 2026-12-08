use host_contract::{HostRequest, HostTime};

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn take_requests_of_wrapped_and_scrollers(&mut self) {
        let mut wrapped_requests = Vec::new();
        let mut wake = None;
        self.tree
            .drain_wrapped(&mut wrapped_requests, &mut self.requests);
        self.tree.drain_scrollers(&mut wrapped_requests, &mut wake);
        for request in wrapped_requests {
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
