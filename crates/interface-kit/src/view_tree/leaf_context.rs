use std::collections::HashMap;
use std::rc::{Rc, Weak};

use geometry::Point;
use host_contract::{Haptic, HostRequest, RequestId, ServiceRequest};

use crate::describing::moved_to_place;
use crate::view_tree::kit_app::hold_wakes::WakesAsked;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::sent::{Sent, SentMap};

const FIRST_KIT_REQUEST_ID: u64 = 1 << 32;

/// What the views asked for while the kit handled an event: actions for the app or a store between a view and the root,
/// and requests for the host, each service's reply owed to the leaf that asked. It also keeps, from event to event,
/// which wakes the kit has asked for.
pub struct KitRequests<A> {
    pub(crate) wakes_asked: WakesAsked,
    actions: Vec<Sent<A>>,
    host_requests: Vec<HostRequest>,
    next_request_id: u64,
    plays_haptics: bool,
    askers: LeavesByRequest<A>,
    drainers: LeavesByRequest<A>,
}

impl<A> KitRequests<A> {
    pub(crate) fn new() -> Self {
        Self {
            wakes_asked: WakesAsked::default(),
            actions: Vec::new(),
            host_requests: Vec::new(),
            next_request_id: FIRST_KIT_REQUEST_ID,
            plays_haptics: false,
            askers: HashMap::new(),
            drainers: HashMap::new(),
        }
    }

    pub(crate) const fn set_plays_haptics(&mut self, plays_haptics: bool) {
        self.plays_haptics = plays_haptics;
    }

    pub(crate) fn send(&mut self, action: Sent<A>) {
        self.actions.push(action);
    }

    pub(crate) fn take_actions(&mut self) -> Vec<Sent<A>> {
        std::mem::take(&mut self.actions)
    }

    pub(crate) fn press(&mut self, action: Sent<A>, haptic: Option<Haptic>) {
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
        self.put_first_what_later_requests_go_by();
        requests.append(&mut self.host_requests);
    }

    fn put_first_what_later_requests_go_by(&mut self) {
        self.host_requests.sort_by_key(|request| {
            !matches!(
                request,
                HostRequest::CloseAlert(_)
                    | HostRequest::CloseDayPicker(_)
                    | HostRequest::SetAppearance(_)
            )
        });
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

    pub(crate) fn drained_by(
        &mut self,
        leaf: &Rc<dyn Leaf<A>>,
        place: Point,
        drained: &[HostRequest],
    ) {
        if drained.is_empty() {
            return;
        }
        self.drainers
            .retain(|_, (drainer, _)| drainer.strong_count() > 0);
        for request in drained {
            if let HostRequest::Service { id, .. } = request
                && !Self::is_kit_request(*id)
            {
                self.drainers.insert(*id, (Rc::downgrade(leaf), place));
            }
        }
    }

    pub(crate) const fn is_kit_request(id: RequestId) -> bool {
        id.0 >= FIRST_KIT_REQUEST_ID
    }

    pub(crate) fn take_drainer(&mut self, id: RequestId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        live_leaf_of(&mut self.drainers, id)
    }

    pub(crate) fn asker_still_waiting(&self, id: RequestId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        let (leaf, place) = self.askers.get(&id)?;
        leaf.upgrade().map(|leaf| (leaf, *place))
    }

    pub(crate) fn take_asker(&mut self, id: RequestId) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        live_leaf_of(&mut self.askers, id)
    }
}

type LeavesByRequest<A> = HashMap<RequestId, (Weak<dyn Leaf<A>>, Point)>;

fn live_leaf_of<A>(
    leaves: &mut LeavesByRequest<A>,
    id: RequestId,
) -> Option<(Rc<dyn Leaf<A>>, Point)> {
    let (leaf, place) = leaves.remove(&id)?;
    leaf.upgrade().map(|leaf| (leaf, place))
}

trait SentOn<A> {
    fn send(&mut self, sent: Sent<A>);
    fn ask(&mut self, service: ServiceRequest) -> RequestId;
    fn request(&mut self, request: HostRequest);
    fn play_haptic(&mut self, haptic: Haptic);
}

struct MappedSentOn<'outer, 'kit, B, A> {
    outer: &'outer mut LeafContext<'kit, A>,
    map: &'outer SentMap<B, A>,
}

impl<B: 'static, A: 'static> SentOn<B> for MappedSentOn<'_, '_, B, A> {
    fn send(&mut self, sent: Sent<B>) {
        self.outer.send_sent(self.map.sent(sent));
    }

    fn ask(&mut self, service: ServiceRequest) -> RequestId {
        self.outer.ask(service)
    }

    fn request(&mut self, request: HostRequest) {
        self.outer.request(request);
    }

    fn play_haptic(&mut self, haptic: Haptic) {
        self.outer.play_haptic(haptic);
    }
}

enum ContextTarget<'kit, A> {
    Kit {
        requests: &'kit mut KitRequests<A>,
        leaf: &'kit Rc<dyn Leaf<A>>,
        place: Point,
    },
    Mapped(Box<dyn SentOn<A> + 'kit>),
}

/// What a leaf's event is given: a way to send the app an action, and a way to ask the host for something.
pub struct LeafContext<'kit, A> {
    target: ContextTarget<'kit, A>,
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
        place: Point,
    ) -> Self {
        Self {
            target: ContextTarget::Kit {
                requests,
                leaf,
                place,
            },
        }
    }

    pub(crate) fn mapped<'outer, B: 'static>(
        &'outer mut self,
        map: &'outer SentMap<B, A>,
    ) -> LeafContext<'outer, B>
    where
        A: 'static,
    {
        LeafContext {
            target: ContextTarget::Mapped(Box::new(MappedSentOn { outer: self, map })),
        }
    }

    fn send_sent(&mut self, sent: Sent<A>) {
        match &mut self.target {
            ContextTarget::Kit { requests, .. } => requests.send(sent),
            ContextTarget::Mapped(outer) => outer.send(sent),
        }
    }

    /// Sends `action` up from the leaf: to the store or the mapping at the nearest boundary around it, or to the app,
    /// which applies it once the event is handled.
    pub fn send(&mut self, action: A) {
        self.send_sent(Sent::Action(action));
    }

    /// Asks the host for a service, such as the clipboard or a haptic; the reply goes to this leaf's
    /// [`Leaf::reply`] with the id returned, given a context at the leaf's place when it asked.
    pub fn ask(&mut self, service: ServiceRequest) -> RequestId {
        match &mut self.target {
            ContextTarget::Kit {
                requests,
                leaf,
                place,
            } => requests.ask_for(leaf, *place, service),
            ContextTarget::Mapped(outer) => outer.ask(service),
        }
    }

    /// Plays `haptic`, on a host that plays them.
    pub fn play_haptic(&mut self, haptic: Haptic) {
        match &mut self.target {
            ContextTarget::Kit { requests, .. } => requests.play_haptic(haptic),
            ContextTarget::Mapped(outer) => outer.play_haptic(haptic),
        }
    }

    /// Asks the host for something that has no reply, such as a scroller, whose region is given in the leaf's own
    /// coordinates and moved into the app area. No other request's places are moved: a text input request's stay in
    /// the leaf's coordinates (`docs/not-yet.md`).
    pub fn request(&mut self, mut request: HostRequest) {
        match &mut self.target {
            ContextTarget::Kit {
                requests, place, ..
            } => {
                if let HostRequest::SetScroller(scroller) = &mut request {
                    scroller.region = moved_to_place(scroller.region, *place);
                }
                requests.request(request);
            }
            ContextTarget::Mapped(outer) => outer.request(request),
        }
    }
}
