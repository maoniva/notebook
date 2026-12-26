use block2::RcBlock;
use dispatch2::{
    _dispatch_source_type_memorypressure, DispatchObject, DispatchQueue, DispatchRetained,
    DispatchSource, dispatch_source_memorypressure_flags_t,
};
use objc2::MainThreadMarker;

const WARNED_AT: [dispatch_source_memorypressure_flags_t; 2] = [
    dispatch_source_memorypressure_flags_t::DISPATCH_MEMORYPRESSURE_WARN,
    dispatch_source_memorypressure_flags_t::DISPATCH_MEMORYPRESSURE_CRITICAL,
];

/// The system's warnings that memory is short, listened to until it is dropped.
pub struct MemoryPressureWarnings {
    source: DispatchRetained<DispatchSource>,
}

impl MemoryPressureWarnings {
    /// Calls `warned` on the main thread each time the system's memory pressure comes to its warning or its critical
    /// level.
    pub fn listen(mtm: MainThreadMarker, warned: impl Fn() + 'static) -> Self {
        let _ = mtm;
        let levels = WARNED_AT.iter().fold(0, |levels, level| levels | level.0);
        let mask = usize::try_from(levels).unwrap_or_default();
        // SAFETY: the type is a constant the system defines and never frees, which takes no handle and the memory
        // pressure levels as its mask.
        let source = unsafe {
            DispatchSource::new(
                (&raw const _dispatch_source_type_memorypressure).cast_mut(),
                0,
                mask,
                Some(DispatchQueue::main()),
            )
        };
        let handler = RcBlock::new(warned);
        // SAFETY: the source copies the block, and calls it on the main queue alone, whose thread is this one, so what
        // `warned` holds is used and dropped on the thread it was made on.
        unsafe { source.set_event_handler_with_block(RcBlock::as_ptr(&handler)) };
        source.activate();
        Self { source }
    }
}

impl Drop for MemoryPressureWarnings {
    fn drop(&mut self) {
        self.source.cancel();
    }
}
