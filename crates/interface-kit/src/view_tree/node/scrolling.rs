use std::cell::{Cell, RefCell};

use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, ScrollAxis, ScrollerMotion, ScrollerName,
};
use reactive_values::{Derived, GatheredReads, Reactive, Readable};

use crate::kit_scroller::axis::AlongAxis;
use crate::kit_scroller::{KitScroller, KitScrollerPlace, KitScrollerResponse, ScrolledRange};
use crate::view_tree::node::HostStateSeen;
use crate::view_tree::node::Node;
use crate::view_tree::node::NodeOverlay;
use crate::view_tree::node::scroller_pull::{ScrollerPlaceAndMotion, ScrollerPull};
use crate::view_tree::scrolled::ScrollerParts;
use crate::view_tree::sent::Sent;

/// What a scroll view's node keeps: the kit scroller that follows the host's scroller or makes its own momentum, and
/// the offset its content layer is moved by, which it writes whenever the kit scroller moves, and what the host's moves
/// of its scroller make of a pull it hands on.
pub struct NodeScroller {
    kit_scroller: RefCell<KitScroller>,
    offset: Reactive<f64>,
    kept_in: Option<Reactive<f64>>,
    opens_where_left: Cell<bool>,
    axis: ScrollAxis,
    line_length: f32,
    line_length_from: Option<Derived<f32>>,
    start_jump_count: Option<Derived<u32>>,
    start_jumps_made: Cell<Option<u32>>,
    pull: Cell<ScrollerPull>,
    in_sight: Cell<Rect>,
    content_length: Cell<f64>,
    room_below_rows: Cell<f64>,
}

impl NodeScroller {
    pub const fn new(parts: ScrollerParts) -> Self {
        let options = parts.options;
        Self {
            kit_scroller: RefCell::new(
                KitScroller::new(options.scroller, options.axis, options.scroll_bar)
                    .holding_end_under_motion(),
            ),
            offset: parts.offset,
            kept_in: parts.kept_in,
            opens_where_left: Cell::new(parts.opens_where_left),
            axis: options.axis,
            line_length: options.line_length,
            line_length_from: parts.line_length_from,
            start_jump_count: parts.start_jump_count,
            start_jumps_made: Cell::new(None),
            pull: Cell::new(ScrollerPull::Scrolls),
            in_sight: Cell::new(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0))),
            content_length: Cell::new(0.0),
            room_below_rows: Cell::new(0.0),
        }
    }

    /// How far its content is moved from its start: not back past it by a pull handed on.
    pub fn offset(&self) -> f64 {
        (self.pull.get()).content_offset(self.kit_scroller.borrow().offset())
    }

    /// What the last move of the host's scroller made of a pull.
    pub const fn pull(&self) -> ScrollerPull {
        self.pull.get()
    }

    /// Whether the kit scrolls it itself, on a host with no scrollers.
    pub fn is_scrolled_by_the_app(&self) -> bool {
        self.kit_scroller.borrow().is_scrolled_by_the_app()
    }

    pub fn is_at_start_of_app_scrolling(&self) -> bool {
        self.kit_scroller.borrow().is_at_start_of_app_scrolling()
    }

    /// Goes on with the pull that just began and that no drag can take, as [`ScrollerPull::after_no_drag_took_it`]
    /// says: the content scrolls with the scroller, or stays at its start where the scroller was caught on its way
    /// back.
    pub fn go_on_with_no_drag(&self) {
        self.pull.set(self.pull.get().after_no_drag_took_it());
        self.write_offset();
    }

    fn place_and_motion(&self) -> ScrollerPlaceAndMotion {
        let kit_scroller = self.kit_scroller.borrow();
        ScrollerPlaceAndMotion {
            scroller_offset: kit_scroller.offset(),
            motion: kit_scroller.motion(),
        }
    }

    pub fn is_named(&self, name: ScrollerName) -> bool {
        self.kit_scroller.borrow().name() == name
    }

    pub fn region_length(&self, size: Size) -> f32 {
        self.axis.of_size(size)
    }

    pub const fn axis(&self) -> ScrollAxis {
        self.axis
    }

    pub fn is_placed(&self) -> bool {
        self.kit_scroller.borrow().is_placed()
    }

    /// The part of the scroll view that no clipping view around it cuts off, wherever the scroll views around it are
    /// scrolled to.
    pub const fn in_sight(&self) -> Rect {
        self.in_sight.get()
    }

    pub fn scrolled_range(&self) -> ScrolledRange {
        (self.kit_scroller.borrow())
            .scrolled_range(self.in_sight.get().size, self.content_length.get())
    }

    pub fn jump_to(&self, offset: f64) {
        self.kit_scroller
            .borrow_mut()
            .move_to(offset, host_contract::ScrollerMove::Jump);
        self.write_offset();
    }

    pub fn is_settled(&self) -> bool {
        self.kit_scroller.borrow().motion() == ScrollerMotion::Settled
    }

    pub fn is_dragged(&self) -> bool {
        self.kit_scroller.borrow().motion() == ScrollerMotion::Dragging
    }

    pub fn gather_reads(&self, reads: &mut GatheredReads) {
        if let Some(line_length) = self.line_length_from {
            reads.gather(line_length);
        }
        if let Some(jumps) = self.start_jump_count {
            reads.gather(jumps);
        }
    }

    /// Whether the count of jumps back to its start has changed after the stamp `stamp`.
    pub fn jump_asked_after(&self, stamp: u64) -> bool {
        self.start_jump_count
            .is_some_and(|jumps| jumps.newest_read_stamp() > stamp)
    }

    fn jump_to_start_if_asked(&self) {
        let Some(jumps) = self.start_jump_count.map(|jumps| jumps.get()) else {
            return;
        };
        if self
            .start_jumps_made
            .replace(Some(jumps))
            .is_some_and(|made| made != jumps)
        {
            self.jump_to(0.0);
        }
    }

    fn write_offset(&self) {
        let offset = self.offset();
        self.offset.set(offset);
        if let Some(kept_in) = self.kept_in {
            kept_in.set(offset);
        }
    }

    fn take_event(
        &self,
        event: &HostEvent,
        hands_on_a_pull: impl FnOnce() -> bool,
    ) -> KitScrollerResponse {
        let before_scroller_moved = matches!(event.kind, HostEventKind::ScrollerMoved { .. })
            .then(|| self.place_and_motion());
        let response = self.kit_scroller.borrow_mut().handle_event(event);
        if response.taken
            && let Some(before) = before_scroller_moved
        {
            let pull = self.pull.get();
            self.pull
                .set(pull.after_move(before, self.place_and_motion(), hands_on_a_pull()));
        }
        if response.moved {
            self.write_offset();
        }
        response
    }

    fn take_opening_offset(&self) -> Option<f64> {
        let opens = self.opens_where_left.replace(false);
        self.kept_in
            .filter(|_| opens)
            .map(|kept_in| kept_in.get_untracked_for_kit())
    }

    pub(super) fn remove(&self, requests: &mut Vec<HostRequest>) {
        let mut kit_scroller = self.kit_scroller.borrow_mut();
        kit_scroller.hide();
        kit_scroller.drain_requests(requests);
    }

    fn is_at_rest_at_its_end(&self) -> bool {
        self.is_settled() && self.kit_scroller.borrow().is_at_end_past_start()
    }

    fn follow_room_below_rows(&self, room: f32, was_at_its_end: bool) {
        let room = f64::from(room);
        let added = room - self.room_below_rows.replace(room);
        if was_at_its_end && added > 0.0 {
            let end = self.kit_scroller.borrow().farthest_offset();
            self.jump_to(end);
        }
    }

    fn place(&self, region: Rect, covered_foot: f32) {
        self.kit_scroller.borrow_mut().place(KitScrollerPlace {
            region,
            content_length: self.content_length.get()
                + f64::from(self.axis.of_size(Size::new(0.0, covered_foot))),
            line_length: self
                .line_length_from
                .map_or(self.line_length, |length| length.get()),
        });
        self.write_offset();
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Offers `event` to the scroll views, the topmost first: an event about the app to every one, a pointer, a scroll
    /// or a move of the host's scroller until one takes it, and any other to none. Says whether one took it, and adds
    /// what a list sends as a drag of its content begins to `sent`.
    pub fn offer_to_scrollers(&self, event: &HostEvent, sent: &mut Vec<Sent<A>>) -> bool {
        if self.holds.only_plain_views {
            return false;
        }
        let reach = event_reach(event);
        if reach == EventReach::NoScrollView {
            return false;
        }
        let mut taken = false;
        for child in self.children.iter().rev() {
            if child.offer_to_scrollers(event, sent) {
                taken = true;
                if reach == EventReach::FirstTaker {
                    return true;
                }
            }
        }
        if let Some(scroller) = &self.scroller {
            taken |= self.offer_to_own_scroller(scroller, event, sent);
        }
        taken
    }

    pub(super) fn offer_to_own_scroller(
        &self,
        scroller: &NodeScroller,
        event: &HostEvent,
        sent: &mut Vec<Sent<A>>,
    ) -> bool {
        let was_dragged = scroller.is_dragged();
        let response = scroller.take_event(event, || self.hands_on_a_pull());
        if !response.taken {
            return false;
        }
        if let Some(list) = &self.list {
            let by_the_person = !response.only_rounded
                && matches!(
                    event.kind,
                    HostEventKind::Scroll(_) | HostEventKind::ScrollerMoved { .. }
                );
            if by_the_person {
                list.end_reveal();
            }
            if !was_dragged
                && scroller.is_dragged()
                && let Some(drag_begun) = &list.parts.drag_begun
            {
                sent.push(drag_begun());
            }
        }
        true
    }

    /// Moves each scroll view's own momentum, and each list's reveal, on to `time`, the time of the frame about to be
    /// drawn.
    pub fn advance_scrollers(&self, time: HostTime) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(scroller) = &self.scroller {
            let before = scroller.offset();
            scroller.kit_scroller.borrow_mut().advance(time);
            if let Some(list) = &self.list {
                list.advance(time, scroller);
            }
            if scroller.offset().total_cmp(&before).is_ne() {
                scroller.write_offset();
            }
        }
        for child in &self.children {
            child.advance_scrollers(time);
        }
        for overlay in self.overlays.iter().filter_map(NodeOverlay::mounted) {
            overlay.advance_scrollers(time);
        }
    }

    pub(super) fn place_scroller(
        &self,
        content_size: Size,
        host_state: &HostStateSeen,
        shown: Rect,
        in_sight: Rect,
    ) {
        if let Some(scroller) = &self.scroller {
            scroller.in_sight.set(in_sight);
            (scroller.content_length).set(f64::from(scroller.axis.of_size(content_size)));
            if let Some(state) = host_state.state() {
                (scroller.kit_scroller.borrow_mut()).set_scrolling(state.abilities.scrolling);
            }
            scroller.jump_to_start_if_asked();
            match self.rect.overlap(shown) {
                Some(region) => {
                    let opening_offset = scroller.take_opening_offset();
                    let was_at_its_end = scroller.is_at_rest_at_its_end();
                    scroller.place(region, host_state.height_under_covered_foot(region));
                    if let Some(list) = &self.list {
                        let room_below = list.parts.sizes.sizes().room_below;
                        scroller.follow_room_below_rows(room_below, was_at_its_end);
                    }
                    if let (Some(offset), Some(list)) = (opening_offset, &self.list) {
                        list.open_at(offset, scroller, self.rect.size);
                    }
                }
                None => scroller.kit_scroller.borrow_mut().hide(),
            }
        }
    }

    /// Moves every scroll view's requests onto `requests`, and keeps the earliest wake any of them wants.
    pub fn drain_scrollers(
        &mut self,
        requests: &mut Vec<HostRequest>,
        wake: &mut Option<HostTime>,
    ) {
        if self.holds.only_plain_views {
            return;
        }
        requests.append(&mut self.requests_of_views_gone);
        if let Some(scroller) = &self.scroller {
            let kit_scroller = scroller.kit_scroller.borrow();
            if let Some(at) = kit_scroller.wake_at() {
                *wake = Some(wake.map_or(at, |earlier| earlier.min(at)));
            }
            drop(kit_scroller);
            scroller.kit_scroller.borrow_mut().drain_requests(requests);
        }
        for child in &mut self.children {
            child.drain_scrollers(requests, wake);
        }
        for overlay in self
            .overlays
            .iter_mut()
            .filter_map(NodeOverlay::mounted_mut)
        {
            overlay.drain_scrollers(requests, wake);
        }
    }
}

/// Whether `event` is offered to every scroll view, as an event about the app is, rather than until one takes it.
pub const fn reaches_every_scroll_view(event: &HostEvent) -> bool {
    matches!(event_reach(event), EventReach::EveryScrollView)
}

#[derive(PartialEq, Eq)]
enum EventReach {
    EveryScrollView,
    FirstTaker,
    NoScrollView,
}

const fn event_reach(event: &HostEvent) -> EventReach {
    match event.kind {
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_) => EventReach::EveryScrollView,
        HostEventKind::Pointer(_)
        | HostEventKind::Scroll(_)
        | HostEventKind::ScrollerMoved { .. } => EventReach::FirstTaker,
        HostEventKind::Key(_)
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::TextInputEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::PlatformSegmentChosen { .. }
        | HostEventKind::SheetDismissed
        | HostEventKind::HeldRowLifted { .. }
        | HostEventKind::LiftedRowBack
        | HostEventKind::AlertTextChanged { .. }
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => EventReach::NoScrollView,
    }
}
