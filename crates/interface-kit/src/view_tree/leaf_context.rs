use std::collections::HashMap;
use std::rc::{Rc, Weak};

use geometry::Point;
use host_contract::{Haptic, HostRequest, RequestId, ServiceRequest};

use crate::describing::moved_to_place;
use crate::view_tree::leaf::Leaf;

const FIRST_KIT_REQUEST_ID: u64 = 1 << 32;

/// What the views asked for while the kit handled an event: actions for the app, and requests for the host, each
/// service's reply owed to the leaf that asked.
pub struct KitRequests<A> {
    actions: Vec<A>,
    host_requests: Vec<HostRequest>,
    next_request_id: u64,
    plays_haptics: bool,
    askers: HashMap<RequestId, (Weak<dyn Leaf<A>>, Point)>,
}

impl<A> KitRequests<A> {
    pub(crate) fn new() -> Self {
        Self {
            actions: Vec::new(),
            host_requests: Vec::new(),
            next_request_id: FIRST_KIT_REQUEST_ID,
            plays_haptics: false,
            askers: HashMap::new(),
        }
    }

    pub(crate) const fn set_plays_haptics(&mut self, plays_haptics: bool) {
        self.plays_haptics = plays_haptics;
    }

    pub(crate) fn send(&mut self, action: A) {
        self.actions.push(action);
    }

    pub(crate) fn take_actions(&mut self) -> Vec<A> {
        std::mem::take(&mut self.actions)
    }

    pub(crate) fn press(&mut self, action: A, haptic: Option<Haptic>) {
        self.actions.push(action);
        if let Some(haptic) = haptic.filter(|_| self.plays_haptics) {
            self.ask(ServiceRequest::PlayHaptic(haptic));
        }
    }

    pub(crate) fn play_haptic(&mut self, haptic: Haptic) {
        if self.plays_haptics {
            self.ask(ServiceRequest::PlayHaptic(haptic));
        }
    }

    pub(crate) fn request(&mut self, request: HostRequest) {
        self.host_requests.push(request);
    }

    pub(crate) fn want_frame(&mut self) {
        if !self.host_requests.contains(&HostRequest::Frame) {
            self.host_requests.push(HostRequest::Frame);
        }
    }

    pub(crate) fn drain_host_requests(&mut self, requests: &mut Vec<HostRequest>) {
        requests.append(&mut self.host_requests);
    }

    pub(crate) fn ask_for(
        &mut self,
        leaf: &Rc<dyn Leaf<A>>,
        place: Point,
        service: ServiceRequest,
    ) -> RequestId {
        let id = self.ask(service);
        self.askers.insert(id, (Rc::downgrade(leaf), place));
        id
    }

    pub(crate) fn ask(&mut self, service: ServiceRequest) -> RequestId {
        let id = RequestId(self.next_request_id);
        self.next_request_id += 1;
        self.host_requests
            .push(HostRequest::Service { id, service });
        id
    }

    pub(crate) const fn is_kit_request(id: RequestId) -> bool {
        id.0 >= FIRST_KIT_REQUEST_ID
    }

    pub(crate) fn take_asker(&mut self, id: RequestId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        let (asker, place) = self.askers.remove(&id)?;
        asker.upgrade().map(|asker| (asker, place))
    }
}

/// What a leaf's event is given: a way to send the app an action, and a way to ask the host for something.
pub struct LeafContext<'kit, A> {
    requests: &'kit mut KitRequests<A>,
    leaf: &'kit Rc<dyn Leaf<A>>,
    place: Point,
}

impl<A> std::fmt::Debug for LeafContext<'_, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LeafContext")
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

impl<'kit, A> LeafContext<'kit, A> {
    pub(crate) const fn new(
        requests: &'kit mut KitRequests<A>,
        leaf: &'kit Rc<dyn Leaf<A>>,
        place: Point,
    ) -> Self {
        Self {
            requests,
            leaf,
            place,
        }
    }

    /// Sends `action` to the app, which applies it once the event is handled.
    pub fn send(&mut self, action: A) {
        self.requests.send(action);
    }

    /// Asks the host for a service, such as the clipboard or a haptic; the reply goes to this leaf's
    /// [`Leaf::reply`] with the id returned, given a context at the leaf's place when it asked.
    pub fn ask(&mut self, service: ServiceRequest) -> RequestId {
        self.requests.ask_for(self.leaf, self.place, service)
    }

    /// Asks the host for something that has no reply, such as a scroller, whose region is given in the leaf's own
    /// coordinates and moved into the app area. No other request's places are moved: a text input request's stay in
    /// the leaf's coordinates (`docs/not-yet.md`).
    pub fn request(&mut self, mut request: HostRequest) {
        if let HostRequest::SetScroller(scroller) = &mut request {
            scroller.region = moved_to_place(scroller.region, self.place);
        }
        self.requests.request(request);
    }
}
