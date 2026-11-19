use std::ffi::c_void;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFIndex, CFRetained, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, kCFRunLoopCommonModes,
};

/// A way to have a function run on the main thread from any thread: a run loop source added to the main run loop,
/// which a wake signals and the main run loop then performs, once for any number of signals before it gets to it.
pub struct MainThreadWake {
    source: CFRetained<CFRunLoopSource>,
    main_loop: CFRetained<CFRunLoop>,
}

// SAFETY: a wake only signals the source and wakes the main run loop, which Core Foundation documents as safe from
// any thread (`CFRunLoopSourceSignal`, `CFRunLoopWakeUp`); the function the source performs is called by the main
// run loop alone, on the main thread, since the source is added to no other run loop.
unsafe impl Send for MainThreadWake {}
// SAFETY: as for `Send`: every method takes `&self` and only signals and wakes, which are safe from any thread.
unsafe impl Sync for MainThreadWake {}

impl MainThreadWake {
    /// Adds a source to the main run loop that calls `perform` on the main thread after each wake.
    pub fn new<F: Fn() + 'static>(mtm: MainThreadMarker, perform: F) -> Self {
        let perform = Arc::new(perform);
        let mut context = CFRunLoopSourceContext {
            version: 0,
            info: Arc::as_ptr(&perform).cast_mut().cast::<c_void>(),
            retain: Some(retain::<F>),
            release: Some(release::<F>),
            copyDescription: None,
            equal: None,
            hash: None,
            schedule: None,
            cancel: None,
            perform: Some(call::<F>),
        };
        let _ = mtm;
        // SAFETY: the context's `info` points at a live `F` behind an `Arc`, and its `retain` and `release` keep that
        // `Arc`'s count as Core Foundation copies and drops the pointer, so `F` lives while the source can call it.
        // The context is copied by the call, so it need not outlive it. `perform` runs only on the main run loop.
        let source = unsafe { CFRunLoopSource::new(None, CFIndex::MAX - 1, &mut context) }
            .expect("Core Foundation makes a run loop source");
        let main_loop = CFRunLoop::main().expect("the process has a main run loop");
        // SAFETY: `kCFRunLoopCommonModes` is a constant Core Foundation defines before any code runs and never frees.
        let common_modes = unsafe { kCFRunLoopCommonModes };
        main_loop.add_source(Some(&source), common_modes);
        Self { source, main_loop }
    }

    /// Has the main run loop call the function soon. Safe from any thread.
    pub fn wake(&self) {
        self.source.signal();
        self.main_loop.wake_up();
    }
}

unsafe extern "C-unwind" fn retain<F>(info: *const c_void) -> *const c_void {
    // SAFETY: `info` is the pointer `MainThreadWake::new` took from `Arc::as_ptr`, whose `Arc` is still counted.
    unsafe { Arc::increment_strong_count(info.cast::<F>()) };
    info
}

unsafe extern "C-unwind" fn release<F>(info: *const c_void) {
    // SAFETY: `info` is the pointer `MainThreadWake::new` took from `Arc::as_ptr`, retained once for this release.
    unsafe { Arc::decrement_strong_count(info.cast::<F>()) };
}

unsafe extern "C-unwind" fn call<F: Fn()>(info: *mut c_void) {
    // SAFETY: `info` is the pointer `MainThreadWake::new` took from `Arc::as_ptr`, kept alive by the source's
    // retain, and the main run loop calls this on the main thread alone.
    let perform = unsafe { &*info.cast_const().cast::<F>() };
    perform();
}
