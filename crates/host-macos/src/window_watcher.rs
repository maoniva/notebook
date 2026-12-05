use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use host_apple::FinishedFrame;
use objc2_app_kit::{NSEvent, NSScrollView, NSWindow};

/// What a program outside the host is told of the host's windows on macOS, such as a tool that records a trace of
/// their scrolling.
///
/// Each call comes on the main thread, as the host itself sees what it reports.
pub trait WindowWatcher {
    /// A window of the host's opened, holding `scroll_view`, the scroll view the app's scrollers live in.
    fn window_opened(&self, window: &NSWindow, scroll_view: &NSScrollView);
    /// A scroll event reached a scroll view of the host's that has no parent scroll view taking it.
    fn scroll_event(&self, event: &NSEvent);
    /// A scroll view of the host's moved.
    fn scroller_moved(&self);
    /// The host drew and presented a frame of the app, which `took` from the start of the layout pass.
    fn frame_drawn(&self, took: Duration);
    /// The graphics card finished a frame the host presented, as `finished` says.
    fn frame_finished(&self, finished: FinishedFrame);
    /// The host gave up `count` frames it presented whose finishing the graphics card will never report.
    fn frames_lost(&self, count: u32);
}

thread_local! {
    static WATCHER: RefCell<Option<Rc<dyn WindowWatcher>>> = const { RefCell::new(None) };
}

/// Tells `watcher` of every window and scroll view the host makes on this thread from now on, in place of any
/// watcher before it.
pub fn watch_windows(watcher: Rc<dyn WindowWatcher>) {
    WATCHER.with_borrow_mut(|slot| *slot = Some(watcher));
}

/// Tells the watcher, if there is one, what `tell` says.
pub fn tell_watcher(tell: impl FnOnce(&dyn WindowWatcher)) {
    let watcher = WATCHER.with_borrow(Clone::clone);
    if let Some(watcher) = watcher {
        tell(&*watcher);
    }
}
