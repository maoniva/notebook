use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use notebook_sync_net::SyncThreadClock;

const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(2);

/// A clock that stands still until the test moves it, and that remembers the sync thread's next deadline.
#[derive(Clone, Debug)]
pub struct TestClock {
    started: Instant,
    shared: Arc<Mutex<Hands>>,
}

#[derive(Debug, Default)]
struct Hands {
    passed: Duration,
    next_deadline: Option<Instant>,
    times_looked: u64,
}

impl TestClock {
    /// A clock that has not moved.
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            shared: Arc::default(),
        }
    }

    fn hands(&self) -> MutexGuard<'_, Hands> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves the clock on by `time`.
    pub fn advance(&self, time: Duration) {
        self.hands().passed += time;
    }

    /// How many times the sync thread has looked at its next deadline, which it does only between rounds.
    pub fn times_looked(&self) -> u64 {
        self.hands().times_looked
    }

    /// How long from now the deadline the sync thread last waited for is, or `None` before it has waited for one.
    pub fn next_wait(&self) -> Option<Duration> {
        let hands = self.hands();
        let now = self.started + hands.passed;
        hands
            .next_deadline
            .map(|deadline| deadline.saturating_duration_since(now))
    }
}

impl SyncThreadClock for TestClock {
    fn now(&self) -> Instant {
        self.started + self.hands().passed
    }

    fn wait_before_looking_again(&self, deadline: Instant) -> Duration {
        let mut hands = self.hands();
        hands.next_deadline = Some(deadline);
        hands.times_looked += 1;
        if deadline <= self.started + hands.passed {
            Duration::ZERO
        } else {
            LOOK_AGAIN_AFTER
        }
    }
}
