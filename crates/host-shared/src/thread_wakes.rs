use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use host_contract::ThreadWaker;

type Signal = Box<dyn Fn() + Send + Sync>;

/// Whether a thread woke the app since the host last told it, and how to wake the host's main thread: what every
/// host shares of the rules for wakes from another thread.
///
/// The main thread is also woken for what the host itself is to
/// take up there, such as a late answer of the checker of spelling, with the app not marked woken.
#[derive(Default)]
pub struct ThreadWakes {
    woken: AtomicBool,
    signal: Mutex<Option<Signal>>,
}

impl std::fmt::Debug for ThreadWakes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThreadWakes")
            .field("woken", &self.woken)
            .finish_non_exhaustive()
    }
}

impl ThreadWakes {
    /// The waker the host hands the app: each wake marks these woken and calls the signal, if there is one yet.
    pub fn waker(self: &Arc<Self>) -> ThreadWaker {
        let wakes = Arc::clone(self);
        ThreadWaker::new(move || wakes.wake())
    }

    /// Calls `signal`, from the waking thread, at each wake and each [`Self::signal_host`] from now on.
    pub fn signal_with(&self, signal: impl Fn() + Send + Sync + 'static) {
        *self.signal.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(signal));
    }

    /// Whether a thread woke the app since the last call.
    pub fn take(&self) -> bool {
        self.woken.swap(false, Ordering::SeqCst)
    }

    fn wake(&self) {
        self.woken.store(true, Ordering::SeqCst);
        self.signal_host();
    }

    /// Calls the signal, if there is one, without marking the app woken: for something the host itself is to take up
    /// on its main thread. Safe from any thread.
    pub fn signal_host(&self) {
        if let Some(signal) = self
            .signal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            signal();
        }
    }
}
