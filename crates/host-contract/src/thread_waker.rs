use std::fmt;
use std::sync::Arc;

/// A way for any of the app's threads to wake it on the host's main thread, which the host hands the app once with
/// [`App::wake_from_threads_with`](crate::App::wake_from_threads_with).
///
/// [`ThreadWaker::wake`] never waits and never calls the app: the host delivers
/// [`HostEventKind::WokenByThread`](crate::HostEventKind::WokenByThread) later, on its main thread, once for any
/// number of wakes since the last, and always at least once after the last wake.
#[derive(Clone)]
pub struct ThreadWaker(Arc<dyn Fn() + Send + Sync>);

impl ThreadWaker {
    /// A waker that calls `wake` each time a thread wakes the app. A host passes the function that asks its main
    /// thread to deliver the event.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    /// Asks the host to deliver [`HostEventKind::WokenByThread`](crate::HostEventKind::WokenByThread) soon. Safe
    /// to call from any thread, at any time.
    pub fn wake(&self) {
        (self.0)();
    }
}

impl fmt::Debug for ThreadWaker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ThreadWaker")
    }
}
