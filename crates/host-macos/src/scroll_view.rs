use std::cell::{Cell, RefCell};

use geometry::{Point, pixels_from_f64};
use host_contract::{ScrollAxis, ScrollBar, ScrollEvent, Scroller, ScrollerMotion, ScrollerMove};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSClipView, NSEvent, NSEventPhase, NSResponder, NSScrollElasticity, NSScrollView,
    NSScrollViewDidEndLiveScrollNotification, NSView, NSViewBoundsDidChangeNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSPoint, NSRect, NSSize};

use super::host_view::HostContentView;
use super::window_watcher::tell_watcher;
use super::{AcrossAxisGestures, AppKitScroll, ScrollEventPhase, ScrollerMotionTracker};
use host_shared::FrameLog;

/// What the host's scroll view keeps: how it is moving, its axis, and the scroll view it hands gestures across its
/// axis to, or, for the window's own, the gestures across its axis it leaves to the app, until the next layout pass
/// passes them on.
#[derive(Debug)]
pub struct ScrollViewIvars {
    motion: Cell<ScrollerMotionTracker>,
    axis: ScrollAxis,
    parent: RefCell<Option<Weak<HostScrollView>>>,
    handing_to_parent: Cell<Option<bool>>,
    across_axis: Cell<AcrossAxisGestures>,
    passed_on: RefCell<Vec<ScrollEvent>>,
}

define_class!(
    #[unsafe(super(NSScrollView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostScrollView"]
    #[ivars = ScrollViewIvars]
    pub struct HostScrollView;

    impl HostScrollView {
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if let Some(parent) = self.parent_taking(event) {
                parent.scrollWheel(event);
                return;
            }
            if self.leaves_to_app(event) {
                return;
            }
            self.note_scroll_event(event);
            if self.ivars().parent.borrow().is_none() {
                tell_watcher(|watcher| watcher.scroll_event(event));
            }
            // SAFETY: `scrollWheel:` takes the event and returns nothing, on NSScrollView as here.
            let () = unsafe { msg_send![super(self), scrollWheel: event] };
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, event: Option<&NSEvent>) -> bool {
            content_view_takes_first_mouse(self, event)
        }

        #[unsafe(method(liveScrollDidEnd:))]
        fn live_scroll_did_end(&self, _notification: &NSNotification) {
            self.note_live_scroll_ended();
        }

        #[unsafe(method(clipViewBoundsDidChange:))]
        fn clip_view_bounds_did_change(&self, _notification: &NSNotification) {
            tell_watcher(|watcher| watcher.scroller_moved());
            mark_content_view(self);
        }
    }
);

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostDocumentView"]
    pub struct HostDocumentView;

    impl HostDocumentView {
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, event: Option<&NSEvent>) -> bool {
            content_view_takes_first_mouse(self, event)
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

define_class!(
    #[unsafe(super(NSClipView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostClipView"]
    struct HostClipView;

    impl HostClipView {
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, event: Option<&NSEvent>) -> bool {
            content_view_takes_first_mouse(self, event)
        }
    }
);

impl HostScrollView {
    /// A transparent scroll view, `frame` large, that bounces at either end of the vertical axis, with the platform's
    /// scroll bar.
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        Self::along(mtm, frame, ScrollAxis::Vertical, ScrollBar::Shown)
    }

    /// A transparent scroll view along `axis` laid over `parent`, which it hands every scroll event of a gesture
    /// whose first move is mostly across its axis, and each wheel's click that is, deciding once a gesture and
    /// keeping the decision through its momentum: AppKit's own scroll view swallows them otherwise.
    pub fn child_of(
        mtm: MainThreadMarker,
        parent: &Self,
        axis: ScrollAxis,
        scroll_bar: ScrollBar,
    ) -> Retained<Self> {
        let scroll_view = Self::along(mtm, NSRect::ZERO, axis, scroll_bar);
        *scroll_view.ivars().parent.borrow_mut() = Some(Weak::new(parent));
        scroll_view
    }

    fn along(
        mtm: MainThreadMarker,
        frame: NSRect,
        axis: ScrollAxis,
        scroll_bar: ScrollBar,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ScrollViewIvars {
            motion: Cell::new(ScrollerMotionTracker::default()),
            axis,
            parent: RefCell::new(None),
            handing_to_parent: Cell::new(None),
            across_axis: Cell::new(AcrossAxisGestures::default()),
            passed_on: RefCell::new(Vec::new()),
        });
        // SAFETY: `initWithFrame:` is NSScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let bar = scroll_bar == ScrollBar::Shown;
        let (vertical, horizontal) = match axis {
            ScrollAxis::Vertical => (NSScrollElasticity::Allowed, NSScrollElasticity::None),
            ScrollAxis::Horizontal => (NSScrollElasticity::None, NSScrollElasticity::Allowed),
        };
        scroll_view.setContentView(&HostClipView::new(mtm, frame));
        scroll_view.setDrawsBackground(false);
        scroll_view.setHasVerticalScroller(bar && axis == ScrollAxis::Vertical);
        scroll_view.setHasHorizontalScroller(bar && axis == ScrollAxis::Horizontal);
        scroll_view.setAutohidesScrollers(true);
        scroll_view.setAutomaticallyAdjustsContentInsets(false);
        scroll_view.setVerticalScrollElasticity(vertical);
        scroll_view.setHorizontalScrollElasticity(horizontal);
        let clip_view = scroll_view.contentView();
        clip_view.setPostsBoundsChangedNotifications(true);
        let observer: &AnyObject = &scroll_view;
        let centre = NSNotificationCenter::defaultCenter();
        // SAFETY: `liveScrollDidEnd:` and `clipViewBoundsDidChange:` are methods of the observer, defined above,
        // that take the notification and return nothing, as the selector of a notification observer must. The
        // centre does not retain the observer, and since macOS 10.11 needs no removal before the observer is
        // freed.
        unsafe {
            centre.addObserver_selector_name_object(
                observer,
                sel!(liveScrollDidEnd:),
                Some(NSScrollViewDidEndLiveScrollNotification),
                Some(&scroll_view),
            );
            centre.addObserver_selector_name_object(
                observer,
                sel!(clipViewBoundsDidChange:),
                Some(NSViewBoundsDidChangeNotification),
                Some(&clip_view),
            );
        };
        scroll_view
    }

    /// How the scroll view is moving now.
    pub fn motion(&self) -> ScrollerMotion {
        self.ivars().motion.get().motion()
    }

    /// How far the scroll view is moved from its start along its axis, in points.
    pub fn scroller_offset(&self) -> f64 {
        let origin = self.contentView().bounds().origin;
        match self.ivars().axis {
            ScrollAxis::Vertical => origin.y,
            ScrollAxis::Horizontal => origin.x,
        }
    }

    /// The full length that scrolls along its axis, in points.
    pub fn extent(&self) -> f64 {
        let size = self
            .documentView()
            .map_or(NSSize::ZERO, |document_view| document_view.frame().size);
        match self.ivars().axis {
            ScrollAxis::Vertical => size.height,
            ScrollAxis::Horizontal => size.width,
        }
    }

    fn origin_at(&self, offset: f64) -> NSPoint {
        match self.ivars().axis {
            ScrollAxis::Vertical => NSPoint::new(0.0, offset),
            ScrollAxis::Horizontal => NSPoint::new(offset, 0.0),
        }
    }

    fn parent_taking(&self, event: &NSEvent) -> Option<Retained<Self>> {
        let parent = self.ivars().parent.borrow().as_ref()?.load()?;
        let (across, along) = match self.ivars().axis {
            ScrollAxis::Horizontal => (event.scrollingDeltaY(), event.scrollingDeltaX()),
            ScrollAxis::Vertical => (event.scrollingDeltaX(), event.scrollingDeltaY()),
        };
        let mostly_across = across.abs() > along.abs();
        let handing = &self.ivars().handing_to_parent;
        let gesture = phase_of(event.phase());
        let momentum = phase_of(event.momentumPhase());
        let a_wheel_click_alone =
            gesture == ScrollEventPhase::Absent && momentum == ScrollEventPhase::Absent;
        if matches!(
            gesture,
            ScrollEventPhase::MayBegin | ScrollEventPhase::Began
        ) {
            handing.set(None);
        }
        if !a_wheel_click_alone && handing.get().is_none() && (across != 0.0 || along != 0.0) {
            handing.set(Some(mostly_across));
        }
        let hands = if a_wheel_click_alone {
            mostly_across
        } else {
            handing.get().unwrap_or(false)
        };
        hands.then_some(parent)
    }

    /// The gestures across its axis it left to the app since the last call, in the contract's terms, for the layout
    /// pass to pass on.
    pub fn take_passed_on(&self) -> Vec<ScrollEvent> {
        std::mem::take(&mut *self.ivars().passed_on.borrow_mut())
    }

    fn leaves_to_app(&self, event: &NSEvent) -> bool {
        if self.ivars().parent.borrow().is_some() || self.ivars().axis != ScrollAxis::Vertical {
            return false;
        }
        let in_view = self.convertPoint_fromView(event.locationInWindow(), None);
        let y = if self.isFlipped() {
            in_view.y
        } else {
            self.bounds().size.height - in_view.y
        };
        let scroll = AppKitScroll {
            scrolling_delta: (event.scrollingDeltaX(), event.scrollingDeltaY()),
            precise: event.hasPreciseScrollingDeltas(),
            gesture: phase_of(event.phase()),
            momentum: phase_of(event.momentumPhase()),
            position: Point::new(pixels_from_f64(in_view.x), pixels_from_f64(y)),
        };
        let mut gestures = self.ivars().across_axis.get();
        let passed = gestures.pass_on(scroll);
        self.ivars().across_axis.set(gestures);
        let Some(passed) = passed else {
            return false;
        };
        if !passed.is_empty() {
            self.ivars().passed_on.borrow_mut().extend(passed);
            mark_content_view(self);
        }
        true
    }

    /// Puts the scroll view `offset` points from its start at once, moving as `motion` says, as the platform's
    /// scrolling would leave it: for a driven window, whose scripts say where the scroll view goes.
    pub fn drive_to(&self, offset: f64, motion: ScrollerMotion) {
        let mut tracker = self.ivars().motion.get();
        match motion {
            ScrollerMotion::Dragging => {
                tracker.scroll_event(ScrollEventPhase::Changed, ScrollEventPhase::Absent);
            }
            ScrollerMotion::Decelerating => {
                tracker.scroll_event(ScrollEventPhase::Absent, ScrollEventPhase::Changed);
            }
            ScrollerMotion::Settled | ScrollerMotion::Animating => tracker.live_scroll_ended(),
        }
        self.ivars().motion.set(tracker);
        let clip_view = self.contentView();
        clip_view.setBoundsOrigin(self.origin_at(offset));
        self.reflectScrolledClipView(&clip_view);
    }

    fn note_scroll_event(&self, event: &NSEvent) {
        let mut motion = self.ivars().motion.get();
        motion.scroll_event(phase_of(event.phase()), phase_of(event.momentumPhase()));
        self.ivars().motion.set(motion);
    }

    fn note_live_scroll_ended(&self) {
        let mut motion = self.ivars().motion.get();
        motion.live_scroll_ended();
        self.ivars().motion.set(motion);
        mark_content_view(self);
    }
}

impl HostClipView {
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `initWithFrame:` is NSClipView's designated initialiser, and takes a rectangle.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

impl HostDocumentView {
    /// An empty flipped view, `width` wide, whose height is the extent that scrolls.
    pub fn new(mtm: MainThreadMarker, width: f64) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(width, 0.0));
        // SAFETY: `initWithFrame:` is NSView's designated initialiser, and takes a rectangle.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

/// Makes the document view as wide as `width`, keeping its height.
pub fn fit_width(document_view: &HostDocumentView, width: f64) {
    let frame = document_view.frame();
    if frame.size.width.total_cmp(&width).is_ne() {
        document_view.setFrameSize(NSSize::new(width, frame.size.height));
    }
}

fn mark_content_view(scroll_view: &NSView) {
    // SAFETY: `superview` is read on the main thread, which `MainThreadOnly` guarantees for the view, and gives
    // the content view that holds the scroll view, or nothing.
    if let Some(content_view) = unsafe { scroll_view.superview() } {
        content_view.setNeedsLayout(true);
    }
}

fn content_view_takes_first_mouse(view: &NSView, event: Option<&NSEvent>) -> bool {
    let content_view = view
        .window()
        .and_then(|window| window.contentView())
        .and_then(|content_view| content_view.downcast::<HostContentView>().ok());
    content_view
        .zip(event)
        .is_some_and(|(content_view, event)| content_view.takes_first_mouse(event))
}

/// Applies a change of the scroller the app asked for: its extent, and its offset when `offset_moved`.
pub fn apply(
    (scroll_view, document_view): (&HostScrollView, &HostDocumentView),
    scroller: Scroller,
    offset_moved: bool,
    frame_log: Option<&FrameLog>,
) {
    let clip_view = scroll_view.contentView();
    let visible = clip_view.bounds().size;
    document_view.setFrameSize(match scroller.axis {
        ScrollAxis::Vertical => NSSize::new(visible.width, scroller.extent),
        ScrollAxis::Horizontal => NSSize::new(scroller.extent, visible.height),
    });
    if offset_moved {
        clip_view.setBoundsOrigin(scroll_view.origin_at(scroller.scroller_offset));
    }
    scroll_view.reflectScrolledClipView(&clip_view);
    if let Some(frame_log) = frame_log {
        let moved = match scroller.moved {
            ScrollerMove::KeepMotion => "KeepMotion",
            ScrollerMove::Animate | ScrollerMove::Jump => "Jump",
        };
        frame_log.happening(
            "scroller set",
            &format!(
                "name={:?} moved={moved} extent={:.1} offset={:.1} offset_moved={offset_moved} offset_after={:.1} \
                 motion={:?}",
                scroller.name.0,
                scroller.extent,
                scroller.scroller_offset,
                scroll_view.scroller_offset(),
                scroll_view.motion()
            ),
        );
    }
}

/// The host's own scroll view, `frame` large, transparent and bouncing, for a document view other than the
/// app's, such as the platform's own text view to compare the app with.
#[must_use]
pub fn host_scroll_view(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSScrollView> {
    Retained::into_super(HostScrollView::new(mtm, frame))
}

/// The phase of a scroll event, as `AppKit` gives it, in the host's own words.
#[must_use]
pub fn phase_of(phase: NSEventPhase) -> ScrollEventPhase {
    [
        (NSEventPhase::MayBegin, ScrollEventPhase::MayBegin),
        (NSEventPhase::Began, ScrollEventPhase::Began),
        (NSEventPhase::Changed, ScrollEventPhase::Changed),
        (NSEventPhase::Stationary, ScrollEventPhase::Stationary),
        (NSEventPhase::Ended, ScrollEventPhase::Ended),
        (NSEventPhase::Cancelled, ScrollEventPhase::Cancelled),
    ]
    .into_iter()
    .find(|(flag, _)| phase.contains(*flag))
    .map_or(ScrollEventPhase::Absent, |(_, phase)| phase)
}
