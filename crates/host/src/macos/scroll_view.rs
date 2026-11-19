use std::cell::Cell;

use host_contract::{ScrollReason, ScrollerMotion};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSClipView, NSEvent, NSEventPhase, NSResponder, NSScrollElasticity, NSScrollView,
    NSScrollViewDidEndLiveScrollNotification, NSView,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSPoint, NSRect, NSSize};

use super::{ScrollEventPhase, ScrollerMotionTracker};
use crate::apple::ScrollerChange;
use crate::frame_log::FrameLog;

#[derive(Default)]
pub struct ScrollViewIvars {
    motion: Cell<ScrollerMotionTracker>,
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
            self.note_scroll_event(event);
            // SAFETY: `scrollWheel:` takes the event and returns nothing, on NSScrollView as here.
            let () = unsafe { msg_send![super(self), scrollWheel: event] };
        }

        #[unsafe(method(liveScrollDidEnd:))]
        fn live_scroll_did_end(&self, _notification: &NSNotification) {
            self.note_live_scroll_ended();
        }
    }
);

define_class!(
    #[unsafe(super(NSClipView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostClipView"]
    struct HostClipView;

    impl HostClipView {
        #[unsafe(method(setBoundsOrigin:))]
        fn set_bounds_origin(&self, origin: NSPoint) {
            // SAFETY: `setBoundsOrigin:` takes a point and returns nothing, on NSClipView as here.
            let () = unsafe { msg_send![super(self), setBoundsOrigin: origin] };
            self.note_moved();
        }
    }
);

define_class!(
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostDocumentView"]
    pub struct HostDocumentView;

    impl HostDocumentView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl HostScrollView {
    /// A transparent scroll view, `frame` large, that bounces at either end of the vertical axis.
    pub fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ScrollViewIvars::default());
        // SAFETY: `initWithFrame:` is NSScrollView's designated initialiser, and takes a rectangle.
        let scroll_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let clip_view = HostClipView::new(mtm, frame);
        scroll_view.setContentView(&clip_view);
        scroll_view.setDrawsBackground(false);
        scroll_view.setHasVerticalScroller(true);
        scroll_view.setHasHorizontalScroller(false);
        scroll_view.setAutohidesScrollers(true);
        scroll_view.setAutomaticallyAdjustsContentInsets(false);
        scroll_view.setVerticalScrollElasticity(NSScrollElasticity::Allowed);
        scroll_view.setHorizontalScrollElasticity(NSScrollElasticity::None);
        let observer: &AnyObject = &scroll_view;
        // SAFETY: `liveScrollDidEnd:` is a method of the observer, defined above, that takes the notification and
        // returns nothing, as the selector of a notification observer must. The centre does not retain the
        // observer, and since macOS 10.11 needs no removal before the observer is freed.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                observer,
                sel!(liveScrollDidEnd:),
                Some(NSScrollViewDidEndLiveScrollNotification),
                Some(&scroll_view),
            );
        };
        scroll_view
    }

    /// How the scroll view is moving now.
    pub fn motion(&self) -> ScrollerMotion {
        self.ivars().motion.get().motion()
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
        let clip_view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        clip_view.setDrawsBackground(false);
        clip_view
    }

    fn note_moved(&self) {
        // SAFETY: `superview` is read on the main thread, which `MainThreadOnly` guarantees for `self`, and gives
        // the scroll view that holds this clip view, or nothing.
        if let Some(scroll_view) = unsafe { self.superview() } {
            mark_content_view(&scroll_view);
        }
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

/// Applies a move of the scroll view that the app asked for.
pub fn apply(
    scroll_view: &HostScrollView,
    document_view: &HostDocumentView,
    change: ScrollerChange,
    frame_log: Option<&FrameLog>,
) {
    let clip_view = scroll_view.contentView();
    let width = clip_view.bounds().size.width;
    document_view.setFrameSize(NSSize::new(width, change.extent));
    clip_view.setBoundsOrigin(NSPoint::new(0.0, change.offset));
    scroll_view.reflectScrolledClipView(&clip_view);
    if let Some(frame_log) = frame_log {
        let reason = match change.reason {
            ScrollReason::KeepAnchor => "KeepAnchor",
            ScrollReason::Reveal | ScrollReason::Jump => "Jump",
        };
        frame_log.happening(
            "scroller set",
            &format!(
                "reason={reason} extent={:.1} offset={:.1} offset_after={:.1} motion={:?}",
                change.extent,
                change.offset,
                clip_view.bounds().origin.y,
                scroll_view.motion()
            ),
        );
    }
}

fn phase_of(phase: NSEventPhase) -> ScrollEventPhase {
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
