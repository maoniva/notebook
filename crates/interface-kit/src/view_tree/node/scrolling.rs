use std::cell::{Cell, RefCell};
use std::ops::Range;

use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostState, HostTime, ScrollAxis, ScrollerMotion,
    ScrollerName,
};
use reactive_values::{Derived, GatheredReads, Reactive, Readable};

use crate::kit_scroller::axis::AlongAxis;
use crate::kit_scroller::drawn_extent::DrawnExtent;
use crate::kit_scroller::{KitScroller, KitScrollerPlace, ScrolledRange};
use crate::theme::ControlSizes;
use crate::view_tree::node::Node;
use crate::view_tree::node::NodeOverlay;
use crate::view_tree::node::scroller_pull::{ScrollerPlaceAndMotion, ScrollerPull};
use crate::view_tree::scrolled::ScrollerParts;

const CLEAR_OF_VIEWS_AT_WHOLE_PIXELS: f64 = 0.5;

/// The extent of a scroll view's content that is drawn, as last laid out. `covered` is the part of the content inside
/// it, as far across as the scroll view lies in the drawn area around it and in the coordinates of the content's layer,
/// which the layer covers. `drawn_area` is the part of the app area whose views draw and whose rows a list mounts, which
/// reaches far enough past the extent that the shadow of a view outside it that falls inside it is drawn too.
#[derive(Clone, Copy)]
pub struct ScrolledExtent {
    extent: DrawnExtent,
    pub covered: Rect,
    pub drawn_area: Rect,
}

/// What a scroll view's node keeps: the kit scroller that follows the host's scroller or makes its own momentum, and
/// the offset its content layer is moved by, which it writes whenever the kit scroller moves, what the host's moves of
/// its scroller make of a pull it hands on, and the extent of its content that is drawn.
pub struct NodeScroller {
    kit_scroller: RefCell<KitScroller>,
    offset: Reactive<f64>,
    kept_in: Option<Reactive<f64>>,
    axis: ScrollAxis,
    line_length: f32,
    line_length_from: Option<Derived<f32>>,
    start_jump_count: Option<Derived<u32>>,
    start_jumps_made: Cell<Option<u32>>,
    pull: Cell<ScrollerPull>,
    in_sight: Cell<Rect>,
    content_length: Cell<f64>,
    scrolled_extent: Cell<Option<ScrolledExtent>>,
}

fn ends_in_content(content_start: f64, axis: ScrollAxis, rect: Rect) -> Range<f64> {
    let start = f64::from(axis.of_point(rect.origin)) - content_start;
    start..start + f64::from(axis.of_size(rect.size))
}

impl NodeScroller {
    pub const fn new(parts: ScrollerParts) -> Self {
        let options = parts.options;
        Self {
            kit_scroller: RefCell::new(KitScroller::new(
                options.scroller,
                options.axis,
                options.scroll_bar,
            )),
            offset: parts.offset,
            kept_in: parts.kept_in,
            axis: options.axis,
            line_length: options.line_length,
            line_length_from: parts.line_length_from,
            start_jump_count: parts.start_jump_count,
            start_jumps_made: Cell::new(None),
            pull: Cell::new(ScrollerPull::Scrolls),
            in_sight: Cell::new(Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0))),
            content_length: Cell::new(0.0),
            scrolled_extent: Cell::new(None),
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

    /// What of its content was drawn and covered when it was last laid out, or none where only what shows draws.
    pub const fn scrolled_extent(&self) -> Option<ScrolledExtent> {
        self.scrolled_extent.get()
    }

    /// Draws nothing of its content past what shows.
    pub fn draw_only_what_shows(&self) {
        self.scrolled_extent.set(None);
    }

    /// Draws the extent of its content around `viewport`, the part of the app area that shows it, where the content
    /// starts at `content_start` while it is not scrolled.
    pub fn draw_extent_around(&self, viewport: Rect, content_start: Point) -> ScrolledExtent {
        let across = self.axis.across();
        let start_along = f64::from(self.axis.of_point(content_start)) - self.offset();
        let start_across = f64::from(across.of_point(content_start));
        let content_length = self.content_length.get();
        let extent = DrawnExtent::after(
            self.scrolled_extent.get().map(|last| last.extent),
            &ends_in_content(start_along, self.axis, viewport),
            &(0.0..content_length),
        );
        let Range { start, end } = extent.ends();
        let shown_across = ends_in_content(start_across, across, viewport);
        let covered = (self.axis)
            .endless_across(start.max(0.0)..end.min(content_length).ceil())
            .overlap(across.endless_across(shown_across.start.floor()..shown_across.end.ceil()));
        let margin =
            f64::from(ControlSizes::DEEPEST_REACH_OF_A_ROW_SHADOW) + CLEAR_OF_VIEWS_AT_WHOLE_PIXELS;
        let drawn_along = start_along + start - margin..start_along + end + margin;
        let scrolled_extent = ScrolledExtent {
            extent,
            covered: covered.unwrap_or_default(),
            drawn_area: (self.axis.endless_along(viewport))
                .part_inside(self.axis.endless_across(drawn_along)),
        };
        self.scrolled_extent.set(Some(scrolled_extent));
        scrolled_extent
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

    fn take_event(&self, event: &HostEvent, hands_on_a_pull: impl FnOnce() -> bool) -> bool {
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
        response.taken
    }

    pub(super) fn remove(&self, requests: &mut Vec<HostRequest>) {
        let mut kit_scroller = self.kit_scroller.borrow_mut();
        kit_scroller.hide();
        kit_scroller.drain_requests(requests);
    }

    fn place(&self, region: Rect) {
        self.kit_scroller.borrow_mut().place(KitScrollerPlace {
            region,
            content_length: self.content_length.get(),
            line_length: self
                .line_length_from
                .map_or(self.line_length, |length| length.get()),
        });
        self.write_offset();
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Offers `event` to the scroll views, the topmost first: an event about the app to every one, a pointer, a scroll
    /// or a move of the host's scroller until one takes it, and any other to none. Says whether one took it.
    pub fn offer_to_scrollers(&self, event: &HostEvent) -> bool {
        if self.holds.only_plain_views {
            return false;
        }
        let reach = event_reach(event);
        if reach == EventReach::NoScrollView {
            return false;
        }
        let mut taken = false;
        for child in self.children.iter().rev() {
            if child.offer_to_scrollers(event) {
                taken = true;
                if reach == EventReach::FirstTaker {
                    return true;
                }
            }
        }
        if let Some(scroller) = &self.scroller
            && scroller.take_event(event, || self.hands_on_a_pull())
        {
            taken = true;
            let by_the_person = matches!(
                event.kind,
                HostEventKind::Scroll(_) | HostEventKind::ScrollerMoved { .. }
            );
            if let Some(list) = self.list.as_ref().filter(|_| by_the_person) {
                list.end_reveal();
            }
        }
        taken
    }

    /// Moves each scroll view's own momentum, and each list's reveal, on to `time`, the time of the frame about to be
    /// drawn.
    pub fn advance_scrollers(&self, time: HostTime) {
        if self.holds.only_plain_views {
            return;
        }
        if let Some(scroller) = &self.scroller {
            scroller.kit_scroller.borrow_mut().advance(time);
            if let Some(list) = &self.list {
                list.advance(time, scroller);
            }
            scroller.write_offset();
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
        host_state: Option<&HostState>,
        shown: Rect,
        in_sight: Rect,
    ) {
        if let Some(scroller) = &self.scroller {
            scroller.in_sight.set(in_sight);
            (scroller.content_length).set(f64::from(scroller.axis.of_size(content_size)));
            if let Some(state) = host_state {
                (scroller.kit_scroller.borrow_mut()).set_scrolling(state.abilities.scrolling);
            }
            scroller.jump_to_start_if_asked();
            match self.rect.overlap(shown) {
                Some(region) => scroller.place(region),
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
        requests.append(&mut self.removed_scroller_requests);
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
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::MemoryWarning
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => EventReach::NoScrollView,
    }
}
