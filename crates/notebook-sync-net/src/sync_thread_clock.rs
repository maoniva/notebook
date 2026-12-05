use std::time::{Duration, Instant};

/// The time the sync thread goes by when it waits for a backoff or the next read of the key store.
///
/// The program passes [`SystemClock`]; a test passes a clock it moves.
pub trait SyncThreadClock: Send + 'static {
    /// The time now.
    fn now(&self) -> Instant;

    /// How long the sync thread waits for news before it looks at the clock again, when its next deadline is
    /// `deadline`.
    fn wait_before_looking_again(&self, deadline: Instant) -> Duration;
}

/// The system's clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl SyncThreadClock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wait_before_looking_again(&self, deadline: Instant) -> Duration {
        deadline.saturating_duration_since(Instant::now())
    }
}
