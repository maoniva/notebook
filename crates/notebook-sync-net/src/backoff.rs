use std::time::Duration;

use sync_protocol::{ErrorReply, ServerFailure};

/// The first wait after the server could not be reached.
pub const FIRST_UNREACHED_WAIT: Duration = Duration::from_secs(2);

/// The longest wait after the server could not be reached, while the app is in front.
pub const LONGEST_UNREACHED_WAIT: Duration = Duration::from_secs(60);

/// The first wait after the server failed or refused.
pub const FIRST_FAILING_WAIT: Duration = Duration::from_secs(30);

/// The longest wait after the server failed or refused.
pub const LONGEST_FAILING_WAIT: Duration = Duration::from_mins(15);

/// How long the device waits before it tries the server again, after each failure in a row
/// (`docs/design/sync.md`, "Rounds").
///
/// A server that cannot be reached is tried again after 2 s, doubling to 60 s. One that asks the device to wait,
/// with `retry`, is tried again after the wait it gave. One that fails or refuses in any other way is tried again
/// after 30 s, doubling to 15 minutes. A request that succeeds starts both doublings again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backoff {
    next_unreached: Duration,
    next_failing: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            next_unreached: FIRST_UNREACHED_WAIT,
            next_failing: FIRST_FAILING_WAIT,
        }
    }
}

impl Backoff {
    /// How long to wait after `failure`, the newest of the failures in a row.
    pub fn wait_after(&mut self, failure: &ServerFailure) -> Duration {
        match failure {
            ServerFailure::NoReply => {
                let wait = self.next_unreached;
                self.next_unreached = (wait * 2).min(LONGEST_UNREACHED_WAIT);
                wait
            }
            ServerFailure::Refused(ErrorReply::Retry { retry_after }) => {
                Duration::from_secs(retry_after.get())
            }
            ServerFailure::Refused(_) | ServerFailure::BrokeProtocol(_) => {
                let wait = self.next_failing;
                self.next_failing = (wait * 2).min(LONGEST_FAILING_WAIT);
                wait
            }
        }
    }

    /// Starts both doublings again, after a request succeeded or when the app comes to the front.
    pub fn start_again(&mut self) {
        *self = Self::default();
    }
}
