use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSEventType, NSScrollView, NSTextView, NSView, NSWindow};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver, kCFRunLoopCommonModes,
};
use objc2_core_graphics::CGScrollEventUnit;
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use super::application::keep_in_sight;
use super::scroll_input::{ScrollInputStep, ScrollTraceOptions};
use super::scroll_playing::{
    jump, knob_middle, mouse_event, post_mouse, send_scroll_event, track_point,
};
use super::{ScrollEventPhase, ScrollTrace, ScrollTraceEntry};

const FIRST: isize = 0;
const AFTER_THE_COMMIT_OF_CORE_ANIMATION: isize = 2_000_001;
const MILLISECONDS_IN_A_SECOND: f64 = 1000.0;

struct Tracing {
    started_s: f64,
    trace: ScrollTrace,
    window: Retained<NSWindow>,
    scroll_view: Retained<NSScrollView>,
    steps: VecDeque<ScrollInputStep>,
    plays_a_scroll: bool,
    closing: bool,
    committed_scroller_offset: Option<f64>,
    drawn_since_commit: bool,
    seen_extent: Option<(f64, f64)>,
    pressed_pointer: Option<NSPoint>,
    pressed_view: Option<Retained<NSView>>,
    trace_file: PathBuf,
    display_link: Option<Retained<CADisplayLink>>,
    commit_observers: Vec<CFRetained<CFRunLoopObserver>>,
    turn_started_s: Option<f64>,
}

thread_local! {
    static TRACING: RefCell<Option<Tracing>> = const { RefCell::new(None) };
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
            refreshed(display_link);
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
            gesture: super::scroll_view::phase_of(event.phase()),
            momentum: super::scroll_view::phase_of(event.momentumPhase()),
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

/// Notes what the frame the app just drew showed, if a trace is being recorded.
pub fn note_frame_contents(contents: super::FrameContents) {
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

fn with_tracing(note: impl FnOnce(&mut Tracing)) {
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

fn refreshed(display_link: &CADisplayLink) {
    let step = TRACING.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return None;
        };
        let tracing = slot.as_mut()?;
        let at_ms = tracing.ms_at(display_link.timestamp());
        let interval_ms = display_link.duration() * MILLISECONDS_IN_A_SECOND;
        tracing
            .trace
            .entries
            .push(ScrollTraceEntry::Refresh { at_ms, interval_ms });
        tracing.next_step()
    });
    if let Some(step) = step {
        play(&step);
    }
}

enum Played {
    Step(ScrollInputStep),
    Close,
}

impl Tracing {
    fn ms_at(&self, at_s: f64) -> f64 {
        (at_s - self.started_s) * MILLISECONDS_IN_A_SECOND
    }

    fn ms_now(&self) -> f64 {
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

fn play(played: &Played) {
    let Some((window, scroll_view, pressed_pointer)) = TRACING.with_borrow(|slot| {
        slot.as_ref().map(|tracing| {
            (
                tracing.window.clone(),
                tracing.scroll_view.clone(),
                tracing.pressed_pointer,
            )
        })
    }) else {
        return;
    };
    let step = match *played {
        Played::Close => {
            window.performClose(None);
            return;
        }
        Played::Step(step) => step,
    };
    match step {
        ScrollInputStep::Gesture { gesture, delta_y } => {
            send_scroll_event(
                &scroll_view,
                CGScrollEventUnit::Pixel,
                (0.0, delta_y),
                gesture,
            );
        }
        ScrollInputStep::WheelClick { lines } => {
            send_scroll_event(
                &scroll_view,
                CGScrollEventUnit::Line,
                (0.0, f64::from(lines)),
                ScrollEventPhase::Absent,
            );
        }
        ScrollInputStep::Rest => {}
        ScrollInputStep::JumpToStart => jump(&scroll_view, false),
        ScrollInputStep::JumpToEnd => jump(&scroll_view, true),
        ScrollInputStep::KnobPress => press_knob(&window, &scroll_view),
        ScrollInputStep::KnobDrag { track_fraction } => {
            drag_knob(&window, &scroll_view, track_fraction);
        }
        ScrollInputStep::KnobRelease => {
            if let Some(pointer) = pressed_pointer {
                post_mouse(&window, NSEventType::LeftMouseUp, pointer);
            }
        }
        ScrollInputStep::SelectionRelease => release_selection(&window, pressed_pointer),
        ScrollInputStep::SelectionPress => press_selection(&window, &scroll_view),
        ScrollInputStep::SelectionDrag { past_the_end } => {
            drag_selection(&window, &scroll_view, past_the_end);
        }
    }
}

fn press_knob(window: &NSWindow, scroll_view: &NSScrollView) {
    let Some(scroller) = scroll_view.verticalScroller() else {
        return;
    };
    scroll_view.flashScrollers();
    let fraction = knob_middle(&scroller);
    let pointer = track_point(&scroller, fraction);
    note_knob_dragged(pointer, fraction);
    if let Some(press) = mouse_event(window, NSEventType::LeftMouseDown, pointer) {
        scroller.mouseDown(&press);
    }
}

fn drag_knob(window: &NSWindow, scroll_view: &NSScrollView, track_fraction: f64) {
    let Some(scroller) = scroll_view.verticalScroller() else {
        return;
    };
    let pointer = track_point(&scroller, track_fraction);
    post_mouse(window, NSEventType::LeftMouseDragged, pointer);
    note_knob_dragged(pointer, track_fraction);
}

fn note_knob_dragged(pointer: NSPoint, track_fraction: f64) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.pressed_pointer = Some(pointer);
        tracing.trace.entries.push(ScrollTraceEntry::KnobDragged {
            at_ms,
            track_fraction,
        });
    });
}

fn press_selection(window: &NSWindow, scroll_view: &NSScrollView) {
    let frame = scroll_view.convertRect_toView(scroll_view.bounds(), None);
    let pointer = NSPoint::new(
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    );
    let pressed_view = window
        .contentView()
        .and_then(|content_view| content_view.hitTest(pointer));
    with_tracing(|tracing| {
        tracing.pressed_pointer = Some(pointer);
        tracing.pressed_view.clone_from(&pressed_view);
    });
    if let (Some(view), Some(press)) = (
        pressed_view,
        mouse_event(window, NSEventType::LeftMouseDown, pointer),
    ) {
        view.mouseDown(&press);
    }
}

fn drag_selection(window: &NSWindow, scroll_view: &NSScrollView, past_the_end: f64) {
    let frame = scroll_view.convertRect_toView(scroll_view.bounds(), None);
    let y = if past_the_end < 0.0 {
        frame.origin.y + frame.size.height - past_the_end
    } else {
        frame.origin.y - past_the_end
    };
    let pointer = NSPoint::new(frame.origin.x + frame.size.width / 2.0, y);
    let pressed_view = TRACING.with_borrow(|slot| {
        slot.as_ref()
            .and_then(|tracing| tracing.pressed_view.clone())
    });
    match pressed_view {
        Some(view) if !view.isKindOfClass(NSTextView::class()) => {
            if let Some(drag) = mouse_event(window, NSEventType::LeftMouseDragged, pointer) {
                view.mouseDragged(&drag);
            }
        }
        _ => post_mouse(window, NSEventType::LeftMouseDragged, pointer),
    }
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.pressed_pointer = Some(pointer);
        tracing
            .trace
            .entries
            .push(ScrollTraceEntry::SelectionDragged {
                at_ms,
                past_the_end,
            });
    });
}

fn release_selection(window: &NSWindow, pointer: Option<NSPoint>) {
    let Some(pointer) = pointer else {
        return;
    };
    let pressed_view = TRACING.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|tracing| tracing.pressed_view.take())
    });
    match pressed_view {
        Some(view) if !view.isKindOfClass(NSTextView::class()) => {
            if let Some(release) = mouse_event(window, NSEventType::LeftMouseUp, pointer) {
                view.mouseUp(&release);
            }
        }
        _ => post_mouse(window, NSEventType::LeftMouseUp, pointer),
    }
}
