use std::collections::HashMap;
use std::rc::{Rc, Weak};

use host_contract::{HostRequest, RequestId, ServiceRequest};

use crate::view_tree::leaf::Leaf;

/// The first id the kit gives a service it asks for; the ids below it are left to the wrapped controls.
const FIRST_KIT_REQUEST_ID: u64 = 1 << 32;

/// What the views asked for while the kit handled an event: actions for the app, and requests for the host, each
/// service's reply owed to the leaf that asked.
pub struct KitRequests<A> {
    pub(crate) actions: Vec<A>,
    pub(crate) requests: Vec<HostRequest>,
    last_request_id: u64,
    askers: HashMap<RequestId, Weak<dyn Leaf<A>>>,
}

impl<A> KitRequests<A> {
    pub(crate) fn new() -> Self {
        Self {
            actions: Vec::new(),
            requests: Vec::new(),
            last_request_id: FIRST_KIT_REQUEST_ID,
            askers: HashMap::new(),
        }
    }

    pub(crate) fn ask(&mut self, service: ServiceRequest) -> RequestId {
        self.last_request_id += 1;
        let id = RequestId(self.last_request_id);
        self.requests.push(HostRequest::Service { id, service });
        id
    }

    pub(crate) const fn is_kit_request(id: RequestId) -> bool {
        id.0 > FIRST_KIT_REQUEST_ID
    }

    pub(crate) fn take_asker(&mut self, id: RequestId) -> Option<Rc<dyn Leaf<A>>> {
        self.askers.remove(&id).and_then(|asker| asker.upgrade())
    }
}

/// What a leaf's event is given: a way to send the app an action, and a way to ask the host for something.
pub struct LeafContext<'kit, A> {
    requests: &'kit mut KitRequests<A>,
    leaf: &'kit Rc<dyn Leaf<A>>,
}

impl<A> std::fmt::Debug for LeafContext<'_, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeafContext").finish_non_exhaustive()
    }
}

impl<'kit, A> LeafContext<'kit, A> {
    pub(crate) const fn new(
        requests: &'kit mut KitRequests<A>,
        leaf: &'kit Rc<dyn Leaf<A>>,
    ) -> Self {
        Self { requests, leaf }
    }

    /// Sends `action` to the app, which applies it once the event is handled.
    pub fn send(&mut self, action: A) {
        self.requests.actions.push(action);
    }

    /// Asks the host for a service, such as the clipboard or a haptic; the reply goes to this leaf's
    /// [`Leaf::reply`] with the id returned.
    pub fn ask(&mut self, service: ServiceRequest) -> RequestId {
        let id = self.requests.ask(service);
        self.requests.askers.insert(id, Rc::downgrade(self.leaf));
        id
    }

    /// Asks the host for something that has no reply, such as a scroller.
    pub fn request(&mut self, request: HostRequest) {
        self.requests.requests.push(request);
    }
}
