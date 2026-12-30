use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use host_contract::{Frame, PointerPhase};

/// What asked for the next frame, as the host saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameCause {
    /// A touch the host took.
    Touch,
    /// The scroll view moved.
    Scroll,
    /// A frame held from the commit before, presented at this refresh.
    HeldFrame,
    /// A thread woke the main thread for the app.
    ThreadWake,
    /// The watcher gave a frame in place of the app's.
    InPlaceOfApp,
}

/// How long the host's two parts of a frame took on the main thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameTimes {
    /// The app's part: building the frame's display list.
    pub app_part: Duration,
    /// Drawing it with Skia and presenting it, on the main thread.
    pub drawing_on_main_thread: Duration,
}

/// What a tool outside the host, such as the measuring build's, is told of the frames the host draws on iOS, and of the
/// touches and the platform's menus.
///
/// Each call comes on the main thread. With no watcher, the host makes none of the calls and asks the graphics card
/// for nothing more than it would.
pub trait FrameWatcher {
    /// The next frame is asked for by `cause`.
    fn frame_asked(&self, cause: FrameCause);
    /// The host passed the app events, which took `took`.
    fn events_passed(&self, took: Duration);
    /// A touch event the platform timed at `timestamp` seconds reached the host, with fingers in `phase`.
    fn touch_arrived(&self, timestamp: f64, phase: PointerPhase);
    /// A layout pass wants a frame.
    fn frame_wanted(&self);
    /// The frame a layout pass wanted is the one on screen already, so none was drawn.
    fn frame_unchanged(&self);
    /// The host drew a frame in `times`, and presented it unless `presented` is false.
    fn frame_drawn(&self, times: FrameTimes, presented: bool);
    /// The platform shows a menu the host opened, `took` after the host turned to it.
    fn platform_menu_shown(&self, took: Duration);
    /// The graphics card finished frames the host presented, each taking its time from the start of drawing it, in
    /// the order presented, after giving up `lost` older ones whose finishing it will never report.
    fn frames_finished(&self, drawing_times: &[Duration], lost: u32);
    /// A layout pass ended, having taken `took`.
    fn layout_pass_ended(&self, took: Duration);
    /// A frame to draw in place of the app's at this layout pass, if the watcher has one, given once.
    fn frame_in_place_of_app(&self) -> Option<Frame>;
}

thread_local! {
    static WATCHER: RefCell<Option<Rc<dyn FrameWatcher>>> = const { RefCell::new(None) };
}

/// Tells `watcher` of every frame the host draws on this thread from now on, in place of any watcher before it.
pub fn watch_frames(watcher: Rc<dyn FrameWatcher>) {
    WATCHER.with_borrow_mut(|slot| *slot = Some(watcher));
}

/// Removes the watcher, so that none is told of anything from now on.
pub fn stop_watching_frames() {
    WATCHER.with_borrow_mut(|slot| *slot = None);
}

/// Tells the watcher, if there is one, what `tell` says, and gives what it answers.
#[cfg(target_os = "ios")]
pub fn tell_frame_watcher<R>(tell: impl FnOnce(&dyn FrameWatcher) -> R) -> Option<R> {
    let watcher = WATCHER.with_borrow(Clone::clone);
    watcher.map(|watcher| tell(&*watcher))
}

/// Whether a watcher is told of the frames.
#[cfg(target_os = "ios")]
pub fn frames_watched() -> bool {
    WATCHER.with_borrow(Option::is_some)
}
