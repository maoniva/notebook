use std::rc::Rc;

use geometry::Point;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PlatformPasteControl,
    TextInputDocument,
};

use crate::describing::moved_to_place;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::leaf_context::KitRequests;
use crate::view_tree::node::Node;
use crate::view_tree::views_seen::{FocusRequest, ViewsSeen};

impl<A: Clone + 'static> Node<A> {
    /// Offers `event` to the wrapped controls, the topmost first, in each one's own coordinates: an event about the
    /// app, such as a change of the host's state or a wake, to every one, and input until one settles it. It gives
    /// how the event ended, used if any control used it, or `None` when none settled it.
    pub fn offer_to_wrapped(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let reach = event_reach(event);
        let mut settled = None;
        for child in self.children.iter_mut().rev() {
            if let Some(outcome) = child.offer_to_wrapped(event) {
                settled = Some(used_by_either(settled, outcome));
                if reach == EventReach::FirstTaker {
                    return settled;
                }
            }
        }
        let mut own_event = event.clone();
        if let Some(position) = event_position(&mut own_event) {
            *position = self.in_own_coordinates(*position);
        }
        if let Some(outcome) = self
            .wrapped
            .as_mut()
            .and_then(|wrapped| wrapped.handle_event(&own_event))
        {
            settled = Some(used_by_either(settled, outcome));
        }
        settled
    }

    /// Offers `event` to the wrapped controls inside the children at `places`, the topmost first, as
    /// [`Self::offer_to_wrapped`] does for the whole tree.
    pub fn offer_to_wrapped_in(
        &mut self,
        event: &HostEvent,
        places: std::ops::Range<usize>,
    ) -> Option<EventOutcome> {
        let reach = event_reach(event);
        let mut settled = None;
        for child in self.children[places].iter_mut().rev() {
            if let Some(outcome) = child.offer_to_wrapped(event) {
                settled = Some(used_by_either(settled, outcome));
                if reach == EventReach::FirstTaker {
                    return settled;
                }
            }
        }
        settled
    }

    /// How many children there are.
    pub const fn child_count(&self) -> usize {
        self.children.len()
    }

    /// The place among the children of the topmost child that holds no wrapped control and takes the pointer at
    /// `point`.
    pub fn topmost_view_child_at(&self, point: Point) -> Option<usize> {
        self.children
            .iter()
            .rposition(|child| !child.holds_wrapped() && child.takes_pointer_at(point))
    }

    /// The place among the children of the topmost child that holds no wrapped control and scrolls at `point`: one
    /// that takes the pointer there, or holds a scroll view there.
    pub fn topmost_view_child_scrolled_at(&self, point: Point) -> Option<usize> {
        self.children.iter().rposition(|child| {
            !child.holds_wrapped() && (child.takes_pointer_at(point) || child.scrolls_at(point))
        })
    }

    fn scrolls_at(&self, point: Point) -> bool {
        !self.is_hidden()
            && self.rect.contains(point)
            && (self.scroller.is_some()
                || self.children.iter().any(|child| child.scrolls_at(point)))
    }

    /// Whether it or a view inside it holds a wrapped control.
    pub fn holds_wrapped(&self) -> bool {
        self.wrapped.is_some() || self.children.iter().any(Self::holds_wrapped)
    }

    /// Whether it or a view inside it holds a wrapped control or a leaf that follows the views.
    pub fn holds_views_follower(&self) -> bool {
        self.wrapped.is_some()
            || self.views_follower().is_some()
            || self.children.iter().any(Self::holds_views_follower)
    }

    fn views_follower(&self) -> Option<&Rc<dyn Leaf<A>>> {
        self.leaf.as_ref().filter(|leaf| leaf.follows_views())
    }

    /// Tells every wrapped control, and every leaf that follows the views, what the views describe and where the kit's
    /// focus is.
    pub fn tell_views_followers(&mut self, views: &ViewsSeen) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.follow_views(views);
        }
        if let Some(leaf) = self.views_follower() {
            leaf.follow_views(views);
        }
        for child in &mut self.children {
            child.tell_views_followers(views);
        }
    }

    /// Takes the focus request of every wrapped control and every leaf that follows the views, in tree order, onto
    /// `requests`.
    pub fn take_followers_focus_requests(&mut self, requests: &mut Vec<FocusRequest>) {
        if let Some(request) = self
            .wrapped
            .as_mut()
            .and_then(|wrapped| wrapped.take_focus_request())
        {
            requests.push(request);
        }
        if let Some(request) = self
            .views_follower()
            .and_then(|leaf| leaf.take_focus_request())
        {
            requests.push(request);
        }
        for child in &mut self.children {
            child.take_followers_focus_requests(requests);
        }
    }

    /// The platform paste control of the first view, in tree order, that places one.
    pub fn paste_control(&self) -> Option<PlatformPasteControl> {
        self.leaf
            .as_ref()
            .and_then(|leaf| leaf.paste_control())
            .or_else(|| self.children.iter().find_map(Self::paste_control))
    }

    pub fn advance_wrapped(&mut self, time: HostTime) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.advance(time);
        }
        if let Some(leaf) = self.leaf.as_ref().filter(|_| !self.is_hidden()) {
            leaf.advance(time);
        }
        for child in &mut self.children {
            child.advance_wrapped(time);
        }
    }

    /// Moves the leaves' and the wrapped controls' requests onto `requests`, a wrapped control's scroller's region moved
    /// into the app area, and keeps in `kit_requests` which leaf drained each service, so its reply goes back to it.
    pub fn drain_wrapped(
        &mut self,
        requests: &mut Vec<HostRequest>,
        kit_requests: &mut KitRequests<A>,
    ) {
        if let Some(leaf) = self.leaf.as_ref().filter(|_| !self.is_hidden()) {
            let first_new = requests.len();
            leaf.drain_requests(requests);
            kit_requests.drained_by(leaf, self.drawn_place, &requests[first_new..]);
        }
        if let Some(wrapped) = &mut self.wrapped {
            let first_new = requests.len();
            wrapped.drain_requests(requests);
            for request in &mut requests[first_new..] {
                if let HostRequest::SetScroller(scroller) = request {
                    scroller.region = moved_to_place(scroller.region, self.drawn_place);
                }
            }
        }
        for child in &mut self.children {
            child.drain_wrapped(requests, kit_requests);
        }
    }

    fn has_text_input(&mut self) -> bool {
        self.wrapped
            .as_mut()
            .is_some_and(|wrapped| wrapped.text_input().is_some())
            || self.children.iter_mut().any(Self::has_text_input)
    }

    /// The text input document of the first wrapped control, in tree order, that has one.
    pub fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        if self
            .wrapped
            .as_mut()
            .is_some_and(|wrapped| wrapped.text_input().is_some())
        {
            return self
                .wrapped
                .as_mut()
                .and_then(|wrapped| wrapped.text_input());
        }
        self.children
            .iter_mut()
            .find_map(|child| child.has_text_input().then_some(child))
            .and_then(Self::text_input)
    }
}

fn used_by_either(settled: Option<EventOutcome>, outcome: EventOutcome) -> EventOutcome {
    if settled == Some(EventOutcome::Handled) {
        EventOutcome::Handled
    } else {
        outcome
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum EventReach {
    EveryWrappedControl,
    FirstTaker,
}

pub(super) const fn event_reach(event: &HostEvent) -> EventReach {
    match event.kind {
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_) => EventReach::EveryWrappedControl,
        HostEventKind::Pointer(_)
        | HostEventKind::Key(_)
        | HostEventKind::Scroll(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => EventReach::FirstTaker,
    }
}

const fn event_position(event: &mut HostEvent) -> Option<&mut Point> {
    match &mut event.kind {
        HostEventKind::Pointer(pointer) => Some(&mut pointer.position),
        HostEventKind::Scroll(scroll) => Some(&mut scroll.position),
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_)
        | HostEventKind::Key(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => None,
    }
}
