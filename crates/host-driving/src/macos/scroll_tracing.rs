use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSScrollView, NSView, NSWindow};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver, kCFRunLoopCommonModes,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectNSDelayedPerforming, NSObjectProtocol, NSPoint, NSRunLoop,
    NSRunLoopCommonModes,
};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use super::keep_in_sight;
use super::scroll_playing::knob_middle;
use super::trace_steps::play;
use crate::scroll_trace::{FrameContents, ScrollTrace, ScrollTraceEntry};
use crate::scroll_trace::{ScrollInputStep, ScrollTraceOptions, step_played_at_s};
use host_apple::FinishedFrame;
use host_macos::parts::phase_of;

const FIRST: isize = 0;
const AFTER_THE_COMMIT_OF_CORE_ANIMATION: isize = 2_000_001;
const MILLISECONDS_IN_A_SECOND: f64 = 1000.0;

pub(super) struct Tracing {
    pub(super) started_s: f64,
    pub(super) trace: ScrollTrace,
    pub(super) window: Retained<NSWindow>,
    pub(super) scroll_view: Retained<NSScrollView>,
    pub(super) steps: VecDeque<ScrollInputStep>,
    pub(super) steps_to_play: VecDeque<Played>,
    pub(super) plays_a_scroll: bool,
    pub(super) closing: bool,
    pub(super) committed_scroller_offset: Option<f64>,
    pub(super) drawn_since_commit: bool,
    pub(super) seen_extent: Option<(f64, f64)>,
    pub(super) pressed_pointer: Option<NSPoint>,
    pub(super) pressed_view: Option<Retained<NSView>>,
    pub(super) trace_file: PathBuf,
    pub(super) display_link: Option<Retained<CADisplayLink>>,
    pub(super) commit_observers: Vec<CFRetained<CFRunLoopObserver>>,
    pub(super) turn_started_s: Option<f64>,
}

thread_local! {
    pub(super) static TRACING: RefCell<Option<Tracing>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTraceRefreshTarget"]
    struct RefreshTarget;

    unsafe impl NSObjectProtocol for RefreshTarget {}

    impl RefreshTarget {
        #[unsafe(method(refresh:))]
        fn refresh(&self, display_link: &CADisplayLink) {
            refreshed(self, display_link);
        }

        #[unsafe(method(playStep:))]
        fn play_step(&self, _nothing: Option<&AnyObject>) {
            play_next_step();
        }
    }
);

impl RefreshTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        unsafe { msg_send![super(this), init] }
    }
}

/// Starts recording a scroll trace of `scroll_view` in `window`, and playing the scroll `options` names, from the
/// next refresh of the display. The window joins whichever Space is active, over an app in full screen too, so that
/// it can be seen and its frames are drawn.
pub fn start(window: &NSWindow, scroll_view: &NSScrollView, options: ScrollTraceOptions) {
    let mtm = MainThreadMarker::from(window);
    keep_in_sight(window);
    let target = RefreshTarget::new(mtm);
    let target_object: &AnyObject = &target;
    // SAFETY: the target is an object of the class defined above, whose `refresh:` takes the display link and
    // returns nothing, as a display link's selector must. The display link retains its target.
    let display_link = unsafe {
        window
            .contentView()
            .map(|view| view.displayLinkWithTarget_selector(target_object, sel!(refresh:)))
    };
    if let Some(display_link) = &display_link {
        // SAFETY: `NSRunLoopCommonModes` is a constant Foundation defines before any code runs and never frees, the
        // display link is a valid, retained `CADisplayLink`, and the main run loop is the one of this, the main,
        // thread.
        unsafe {
            display_link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        }
    }
    let commit_observers = [
        (
            CFRunLoopActivity::BeforeSources.0,
            FIRST,
            Some(sources_starting as LoopCallout),
        ),
        (
            CFRunLoopActivity::BeforeWaiting.0 | CFRunLoopActivity::Exit.0,
            AFTER_THE_COMMIT_OF_CORE_ANIMATION,
            Some(commit_ended as LoopCallout),
        ),
    ]
    .into_iter()
    .filter_map(|(activities, order, callout)| add_loop_observer(activities, order, callout))
    .collect();
    let tracing = Tracing {
        started_s: CACurrentMediaTime(),
        trace: ScrollTrace::default(),
        window: window.retain(),
        scroll_view: scroll_view.retain(),
        plays_a_scroll: !options.scroll.is_empty(),
        steps: options.scroll.into(),
        steps_to_play: VecDeque::new(),
        closing: false,
        committed_scroller_offset: None,
        drawn_since_commit: false,
        seen_extent: None,
        pressed_pointer: None,
        pressed_view: None,
        trace_file: options.trace_file,
        display_link,
        commit_observers,
        turn_started_s: None,
    };
    TRACING.with_borrow_mut(|slot| *slot = Some(tracing));
}

/// Ends the trace and writes it to its file, if a trace is being recorded.
///
/// # Errors
///
/// Returns what went wrong when the file cannot be written.
pub fn finish() -> std::io::Result<Option<PathBuf>> {
    let Some(mut tracing) = TRACING.with_borrow_mut(Option::take) else {
        return Ok(None);
    };
    if let Some(display_link) = tracing.display_link.take() {
        display_link.invalidate();
    }
    for observer in tracing.commit_observers.drain(..) {
        observer.invalidate();
    }
    std::fs::write(&tracing.trace_file, tracing.trace.to_text())?;
    Ok(Some(tracing.trace_file))
}

/// Notes a scroll event that reached the scroll view, if a trace is being recorded.
pub fn note_scroll_event(event: &NSEvent) {
    with_tracing(|tracing| {
        let made_at_s = event.timestamp();
        let at_ms = if made_at_s > 0.0 {
            tracing.ms_at(made_at_s)
        } else {
            tracing.ms_now()
        };
        tracing.trace.entries.push(ScrollTraceEntry::ScrollEvent {
            at_ms,
            gesture: phase_of(event.phase()),
            momentum: phase_of(event.momentumPhase()),
            delta_y: event.scrollingDeltaY(),
        });
    });
}

/// Notes that the scroll view moved, if a trace is being recorded.
pub fn note_scroller_moved() {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        let scroller_offset = tracing.scroll_view.contentView().bounds().origin.y;
        tracing.note_extent(at_ms);
        tracing.trace.entries.push(ScrollTraceEntry::ScrollerMoved {
            at_ms,
            scroller_offset,
        });
    });
}

/// Notes a frame the app drew, which `took` to draw and present, if a trace is being recorded.
pub fn note_frame_drawn(took: Duration) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.drawn_since_commit = true;
        tracing.trace.entries.push(ScrollTraceEntry::FrameDrawn {
            at_ms,
            took_ms: took.as_secs_f64() * MILLISECONDS_IN_A_SECOND,
        });
    });
}

/// Notes a frame the graphics card finished, if a trace is being recorded.
pub fn note_frame_finished(finished: FinishedFrame) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_at(finished.finished_at_s);
        tracing.trace.entries.push(ScrollTraceEntry::FrameFinished {
            at_ms,
            drawing_ms: finished.drawing.as_secs_f64() * MILLISECONDS_IN_A_SECOND,
        });
    });
}

/// Notes frames whose finishing the graphics card will never report, if a trace is being recorded.
pub fn note_frames_lost(count: u32) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing
            .trace
            .entries
            .push(ScrollTraceEntry::FramesLost { at_ms, count });
    });
}

/// Notes what the frame the app just drew showed, if a trace is being recorded.
pub fn note_frame_contents(contents: FrameContents) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.trace.entries.push(ScrollTraceEntry::FrameContents {
            at_ms,
            drawn_items: contents.drawn_items,
            bounce: contents.bounce,
            kept: contents.kept,
        });
    });
}

pub(super) fn with_tracing(note: impl FnOnce(&mut Tracing)) {
    TRACING.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(tracing) = slot.as_mut()
        {
            note(tracing);
        }
    });
}

type LoopCallout =
    unsafe extern "C-unwind" fn(*mut CFRunLoopObserver, CFRunLoopActivity, *mut c_void);

fn add_loop_observer(
    activities: usize,
    order: isize,
    callout: Option<LoopCallout>,
) -> Option<CFRetained<CFRunLoopObserver>> {
    // SAFETY: the default allocator is taken with `None`, the callout is one of the functions below, whose
    // signature is the observer callback's, and no context is passed, which CFRunLoopObserverCreate allows.
    let observer =
        unsafe { CFRunLoopObserver::new(None, activities, true, order, callout, ptr::null_mut()) }?;
    let main_loop = CFRunLoop::main()?;
    // SAFETY: `kCFRunLoopCommonModes` is a constant string that Core Foundation defines and never frees.
    main_loop.add_observer(Some(&observer), unsafe { kCFRunLoopCommonModes });
    Some(observer)
}

unsafe extern "C-unwind" fn sources_starting(
    _observer: *mut CFRunLoopObserver,
    _activity: CFRunLoopActivity,
    _info: *mut c_void,
) {
    with_tracing(|tracing| {
        tracing
            .turn_started_s
            .get_or_insert_with(|| CACurrentMediaTime());
    });
}

unsafe extern "C-unwind" fn commit_ended(
    _observer: *mut CFRunLoopObserver,
    _activity: CFRunLoopActivity,
    _info: *mut c_void,
) {
    with_tracing(Tracing::note_commit);
}

fn refreshed(target: &RefreshTarget, display_link: &CADisplayLink) {
    let step_taken = TRACING.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(tracing) = slot.as_mut() else {
            return false;
        };
        let at_ms = tracing.ms_at(display_link.timestamp());
        let interval_ms = display_link.duration() * MILLISECONDS_IN_A_SECOND;
        tracing
            .trace
            .entries
            .push(ScrollTraceEntry::Refresh { at_ms, interval_ms });
        let Some(step) = tracing.next_step() else {
            return false;
        };
        tracing.steps_to_play.push_back(step);
        true
    });
    if step_taken {
        let now_s = CACurrentMediaTime();
        let delay_s = step_played_at_s(display_link.targetTimestamp(), now_s) - now_s;
        // SAFETY: `playStep:` is the target's own method, which takes an object it ignores and returns nothing, and
        // `NSRunLoopCommonModes` is a constant Foundation defines and never frees. The run loop retains the target
        // until the step is played.
        unsafe {
            target.performSelector_withObject_afterDelay_inModes(
                sel!(playStep:),
                None,
                delay_s,
                &NSArray::from_slice(&[NSRunLoopCommonModes]),
            );
        }
    }
}

fn play_next_step() {
    let step = TRACING.with(|slot| {
        slot.try_borrow_mut()
            .ok()?
            .as_mut()?
            .steps_to_play
            .pop_front()
    });
    if let Some(step) = step {
        play(&step);
    }
}

pub(super) enum Played {
    Step(ScrollInputStep),
    Close,
}

impl Tracing {
    pub(super) fn ms_at(&self, at_s: f64) -> f64 {
        (at_s - self.started_s) * MILLISECONDS_IN_A_SECOND
    }

    pub(super) fn ms_now(&self) -> f64 {
        self.ms_at(CACurrentMediaTime())
    }

    fn next_step(&mut self) -> Option<Played> {
        if let Some(step) = self.steps.pop_front() {
            return Some(Played::Step(step));
        }
        if self.plays_a_scroll && !self.closing {
            self.closing = true;
            return Some(Played::Close);
        }
        None
    }

    fn note_extent(&mut self, at_ms: f64) {
        let extent = self
            .scroll_view
            .documentView()
            .map_or(0.0, |document_view| document_view.frame().size.height);
        let visible_height = self.scroll_view.contentView().bounds().size.height;
        if self.seen_extent.replace((extent, visible_height)) != Some((extent, visible_height)) {
            self.trace.entries.push(ScrollTraceEntry::ScrollerExtent {
                at_ms,
                extent,
                visible_height,
            });
        }
    }

    fn note_commit(&mut self) {
        let turn_started_s = self.turn_started_s.take();
        let scroller_offset = self.scroll_view.contentView().bounds().origin.y;
        let moved =
            self.committed_scroller_offset.replace(scroller_offset) != Some(scroller_offset);
        if !moved && !std::mem::take(&mut self.drawn_since_commit) {
            return;
        }
        self.drawn_since_commit = false;
        let now_s = CACurrentMediaTime();
        let at_ms = self.ms_at(now_s);
        let took_ms = turn_started_s.map_or(0.0, |started_s| {
            (now_s - started_s) * MILLISECONDS_IN_A_SECOND
        });
        let knob_fraction = self
            .scroll_view
            .verticalScroller()
            .map_or(0.0, |scroller| knob_middle(&scroller));
        self.trace.entries.push(ScrollTraceEntry::Committed {
            at_ms,
            scroller_offset,
            knob_fraction,
            took_ms,
        });
    }
}
