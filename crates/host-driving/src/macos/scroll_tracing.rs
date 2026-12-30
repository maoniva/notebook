use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::time::Duration;

use geometry::Point;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSScrollView, NSView, NSWindow};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver, kCFRunLoopCommonModes,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use super::keep_in_sight;
use super::menu_window_watch::MenuWindowWatch;
use super::scroll_playing::knob_middle;
use super::trace_steps::play;
use crate::scroll_trace::{
    FrameContents, FrameMenu, MenuInput, MenuMoment, ScrollTrace, ScrollTraceEntry,
};
use crate::scroll_trace::{RefreshPlay, ScrollInputStep, ScrollPlayback, ScrollTraceOptions};
use host_apple::FinishedFrame;
use host_contract::Menus;
use host_macos::parts::phase_of;
use host_shared::FrameLog;

const FIRST: isize = 0;
const AFTER_THE_COMMIT_OF_CORE_ANIMATION: isize = 2_000_001;
const MILLISECONDS_IN_A_SECOND: f64 = 1000.0;

pub(super) struct Tracing {
    pub(super) started_s: f64,
    pub(super) trace: ScrollTrace,
    pub(super) window: Retained<NSWindow>,
    pub(super) scroll_view: Retained<NSScrollView>,
    pub(super) playback: ScrollPlayback,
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
    pub(super) frame_log: Option<FrameLog>,
    pub(super) menu: TracedMenu,
}

pub(super) struct TracedMenu {
    pub(super) shown_by: Menus,
    asked: bool,
    pub(super) button_middle: Option<Point>,
    drawn_by_the_kit: bool,
    committed_by_the_kit: bool,
    window_watch: Option<MenuWindowWatch>,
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
/// it can be seen and its frames are drawn. A drawing scenario's moments go to `frame_log`.
pub fn start(
    window: &NSWindow,
    scroll_view: &NSScrollView,
    options: ScrollTraceOptions,
    frame_log: Option<FrameLog>,
) {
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
    let opens_menus = options.scroll.contains(&ScrollInputStep::MenuButtonClick);
    let watches_for_windows = opens_menus && options.menus.are_the_platforms();
    let tracing = Tracing {
        started_s: CACurrentMediaTime(),
        trace: ScrollTrace::default(),
        window: window.retain(),
        scroll_view: scroll_view.retain(),
        plays_a_scroll: !options.scroll.is_empty(),
        playback: ScrollPlayback::new(options.scroll),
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
        frame_log,
        menu: TracedMenu {
            shown_by: options.menus,
            asked: false,
            button_middle: None,
            drawn_by_the_kit: false,
            committed_by_the_kit: false,
            window_watch: watches_for_windows.then(MenuWindowWatch::start),
        },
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
    tracing.take_moments_of_menu_windows();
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

/// Notes what the frame the app just drew showed of its menu, if a trace is being recorded.
pub fn note_frame_menu(menu: FrameMenu) {
    with_tracing(|tracing| {
        tracing.menu.button_middle = menu.button_middle;
        tracing.menu.drawn_by_the_kit = menu.shows;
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
        let called_back_after_ms = tracing.ms_now() - at_ms;
        tracing.next_step(called_back_after_ms, interval_ms)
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

    fn next_step(&mut self, called_back_after_ms: f64, interval_ms: f64) -> Option<Played> {
        match self.playback.at_refresh(called_back_after_ms, interval_ms) {
            RefreshPlay::Step(step) => Some(Played::Step(step)),
            RefreshPlay::Done if self.plays_a_scroll && !self.closing => {
                self.closing = true;
                Some(Played::Close)
            }
            RefreshPlay::Wait | RefreshPlay::Done => None,
        }
    }

    pub(super) fn note_menu_asked(&mut self) {
        self.menu.asked = true;
        self.note_menu_input(MenuInput::Asked);
    }

    pub(super) fn note_menu_dismissed(&mut self) -> bool {
        let was_asked = std::mem::take(&mut self.menu.asked);
        if was_asked {
            self.note_menu_input(MenuInput::Dismissed);
        }
        was_asked
    }

    fn note_menu_input(&mut self, input: MenuInput) {
        let moment = match input {
            MenuInput::Asked => MenuMoment::Asked,
            MenuInput::Dismissed => MenuMoment::Dismissed,
        };
        let at_ms = self.ms_now();
        self.trace
            .entries
            .push(ScrollTraceEntry::Menu { at_ms, moment });
        if let Some(watch) = &self.menu.window_watch {
            watch.input_given(input);
        }
    }

    fn note_committed_menu(&mut self, at_ms: f64) {
        let shows = self.menu.drawn_by_the_kit;
        if std::mem::replace(&mut self.menu.committed_by_the_kit, shows) == shows {
            return;
        }
        let moment = if shows {
            MenuMoment::Shown
        } else {
            MenuMoment::Gone
        };
        self.trace
            .entries
            .push(ScrollTraceEntry::Menu { at_ms, moment });
    }

    fn take_moments_of_menu_windows(&mut self) {
        let Some(watch) = self.menu.window_watch.take() else {
            return;
        };
        for (at_s, moment) in watch.finish() {
            let at_ms = self.ms_at(at_s);
            self.trace
                .entries
                .push(ScrollTraceEntry::Menu { at_ms, moment });
        }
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
        self.note_committed_menu(at_ms);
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
