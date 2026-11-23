use std::ffi::c_void;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFIndex, CFRetained, CFRunLoop, CFRunLoopActivity, CFRunLoopObserver, CFRunLoopObserverContext,
    kCFRunLoopCommonModes,
};

use host_apple::{release_arc, retain_arc};

const CORE_ANIMATION_COMMIT_ORDER: CFIndex = 2_000_000;

/// A call at the end of each turn of the main run loop, after Core Animation has committed that turn's
/// transaction, which it does in an observer of the same moment with an earlier order, or just before it commits.
pub struct CommitEnds {
    observer: CFRetained<CFRunLoopObserver>,
}

impl CommitEnds {
    /// Calls `perform` on the main thread after each commit, until the value is dropped.
    pub fn observe<F: Fn() + 'static>(mtm: MainThreadMarker, perform: F) -> Self {
        Self::observe_in_order(mtm, CFIndex::MAX, perform)
    }

    /// Calls `perform` on the main thread at the end of each turn, just before Core Animation commits, until the
    /// value is dropped.
    pub fn observe_before_commit<F: Fn() + 'static>(mtm: MainThreadMarker, perform: F) -> Self {
        Self::observe_in_order(mtm, CORE_ANIMATION_COMMIT_ORDER - 1, perform)
    }

    fn observe_in_order<F: Fn() + 'static>(
        mtm: MainThreadMarker,
        order: CFIndex,
        perform: F,
    ) -> Self {
        let perform = Arc::new(perform);
        let mut context = CFRunLoopObserverContext {
            version: 0,
            info: Arc::as_ptr(&perform).cast_mut().cast::<c_void>(),
            retain: Some(retain_arc::<F>),
            release: Some(release_arc::<F>),
            copyDescription: None,
        };
        let _ = mtm;
        let activities = CFRunLoopActivity::BeforeWaiting | CFRunLoopActivity::Exit;
        // SAFETY: the context's `info` points at a live `F` behind an `Arc`, and its `retain` and `release` keep that
        // `Arc`'s count as Core Foundation copies and drops the pointer, so `F` lives while the observer can call it.
        // The context is copied by the call, so it need not outlive it. The observer is added to the main run loop
        // only, so `call` runs on the main thread.
        let observer = unsafe {
            CFRunLoopObserver::new(
                None,
                activities.0,
                true,
                order,
                Some(call::<F>),
                &raw mut context,
            )
        }
        .expect("Core Foundation makes a run loop observer");
        let main_loop = CFRunLoop::main().expect("the process has a main run loop");
        // SAFETY: `kCFRunLoopCommonModes` is a constant Core Foundation defines before any code runs and never frees.
        let common_modes = unsafe { kCFRunLoopCommonModes };
        main_loop.add_observer(Some(&observer), common_modes);
        Self { observer }
    }
}

impl Drop for CommitEnds {
    fn drop(&mut self) {
        self.observer.invalidate();
    }
}

unsafe extern "C-unwind" fn call<F: Fn()>(
    _observer: *mut CFRunLoopObserver,
    _activity: CFRunLoopActivity,
    info: *mut c_void,
) {
    // SAFETY: `info` is the pointer `CommitEnds::observe` took from `Arc::as_ptr`, kept alive by the observer's
    // retain of it while the observer can call this.
    let perform = unsafe { &*info.cast::<F>() };
    perform();
}
