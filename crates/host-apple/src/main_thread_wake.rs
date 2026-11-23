use std::ffi::c_void;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFIndex, CFRetained, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, kCFRunLoopCommonModes,
};

/// A way to have a function run on the main thread from any thread.
///
/// It is a run loop source added to the main run loop, which a wake signals and the main run loop then performs, once
/// for any number of signals before it gets to it.
///
/// The source and the main run loop are kept for the life of the process, as the host's window is, and a wake holds
/// only their addresses, so it can be sent to any thread.
#[derive(Clone, Copy, Debug)]
pub struct MainThreadWake {
    source: usize,
    main_loop: usize,
}

impl MainThreadWake {
    /// Adds a source to the main run loop that calls `perform` on the main thread after each wake.
    ///
    /// # Panics
    ///
    /// When Core Foundation makes no run loop source, or the process has no main run loop.
    pub fn new<F: Fn() + 'static>(mtm: MainThreadMarker, perform: F) -> Self {
        let perform = Arc::new(perform);
        let mut context = CFRunLoopSourceContext {
            version: 0,
            info: Arc::as_ptr(&perform).cast_mut().cast::<c_void>(),
            retain: Some(retain_arc::<F>),
            release: Some(release_arc::<F>),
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
        let source = unsafe { CFRunLoopSource::new(None, CFIndex::MAX - 1, &raw mut context) }
            .expect("Core Foundation makes a run loop source");
        let main_loop = CFRunLoop::main().expect("the process has a main run loop");
        // SAFETY: `kCFRunLoopCommonModes` is a constant Core Foundation defines before any code runs and never frees.
        let common_modes = unsafe { kCFRunLoopCommonModes };
        main_loop.add_source(Some(&source), common_modes);
        Self {
            source: CFRetained::into_raw(source).as_ptr().expose_provenance(),
            main_loop: CFRetained::into_raw(main_loop).as_ptr().expose_provenance(),
        }
    }

    /// Has the main run loop call the function soon. Safe from any thread.
    pub fn wake(self) {
        // SAFETY: both addresses are of objects `new` retained and never released, so they live as long as the
        // process; signalling a source and waking a run loop are documented as safe from any thread
        // (`CFRunLoopSourceSignal`, `CFRunLoopWakeUp`), and neither touches what the main thread alone may.
        let (source, main_loop) = unsafe {
            (
                &*std::ptr::with_exposed_provenance::<CFRunLoopSource>(self.source),
                &*std::ptr::with_exposed_provenance::<CFRunLoop>(self.main_loop),
            )
        };
        source.signal();
        main_loop.wake_up();
    }
}

/// A run loop context's `retain` for an `info` that points at the value of an `Arc<F>`: counts one more `Arc`.
///
/// # Safety
///
/// `info` must be a pointer taken from `Arc::as_ptr` of an `Arc<F>` that is still counted.
#[must_use]
pub unsafe extern "C-unwind" fn retain_arc<F>(info: *const c_void) -> *const c_void {
    // SAFETY: the caller promises `info` came from `Arc::as_ptr` of an `Arc<F>` that is still counted.
    unsafe { Arc::increment_strong_count(info.cast::<F>()) };
    info
}

/// A run loop context's `release` for an `info` that [`retain_arc`] retained: counts one `Arc` fewer.
///
/// # Safety
///
/// `info` must be a pointer taken from `Arc::as_ptr` of an `Arc<F>`, counted once for this release.
pub unsafe extern "C-unwind" fn release_arc<F>(info: *const c_void) {
    // SAFETY: the caller promises `info` came from `Arc::as_ptr` of an `Arc<F>` counted once for this release.
    unsafe { Arc::decrement_strong_count(info.cast::<F>()) };
}

unsafe extern "C-unwind" fn call<F: Fn()>(info: *mut c_void) {
    // SAFETY: `info` is the pointer `MainThreadWake::new` took from `Arc::as_ptr`, kept alive by the source's
    // retain, and the main run loop calls this on the main thread alone.
    let perform = unsafe { &*info.cast_const().cast::<F>() };
    perform();
}
