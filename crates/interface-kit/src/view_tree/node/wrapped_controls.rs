use geometry::Point;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime, PlatformPasteControl,
    TextInputDocument,
};

use crate::describing::ControlId;
use crate::describing::moved_to_place;
use crate::view_tree::node::Node;
use crate::view_tree::view::{PasteControlPlace, SelectionSide};
use crate::view_tree::wrapped::{ViewsSeen, WrappedControl};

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

    /// Tells every wrapped control what the views beside it describe and did.
    pub fn tell_wrapped(&mut self, views: &ViewsSeen) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.follow_views(views);
        }
        for child in &mut self.children {
            child.tell_wrapped(views);
        }
    }

    /// The control the first wrapped control, in tree order, that keeps the keyboard's focus holds it on.
    pub fn wrapped_focus(&self) -> Option<ControlId> {
        self.wrapped
            .as_ref()
            .and_then(|wrapped| wrapped.keyboard_focus())
            .or_else(|| self.children.iter().find_map(Self::wrapped_focus))
    }

    /// The place among the children of the first child marked to draw over the selection, if any.
    pub fn first_child_over_selection(&self) -> Option<usize> {
        self.children
            .iter()
            .position(|child| child.selection_side == SelectionSide::Over)
    }

    /// The platform paste control of the first wrapped control, in tree order, that gives one, or else of the first
    /// view that places one.
    pub fn paste_control(&self) -> Option<PlatformPasteControl> {
        self.wrapped_paste_control()
            .or_else(|| self.placed_paste_control())
    }

    fn wrapped_paste_control(&self) -> Option<PlatformPasteControl> {
        self.wrapped
            .as_ref()
            .and_then(|wrapped| wrapped.paste_control())
            .or_else(|| self.children.iter().find_map(Self::wrapped_paste_control))
    }

    fn placed_paste_control(&self) -> Option<PlatformPasteControl> {
        self.paste_control
            .as_ref()
            .and_then(PasteControlPlace::now)
            .or_else(|| self.children.iter().find_map(Self::placed_paste_control))
    }

    pub fn advance_wrapped(&mut self, time: HostTime) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.advance(time);
        }
        for child in &mut self.children {
            child.advance_wrapped(time);
        }
    }

    /// Moves the wrapped controls' requests onto `requests`, a scroller's region moved into the app area.
    pub fn drain_wrapped(&mut self, requests: &mut Vec<HostRequest>) {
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
            child.drain_wrapped(requests);
        }
    }

    pub fn gather_wrapped<'node>(&'node self, wrapped: &mut Vec<&'node dyn WrappedControl>) {
        if let Some(control) = &self.wrapped {
            wrapped.push(control.as_ref());
        }
        for child in &self.children {
            child.gather_wrapped(wrapped);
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
