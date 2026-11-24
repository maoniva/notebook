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
/// with `retry`, is tried again after the wait it gave. One that fails, refuses in any other way or breaks the
/// protocol is tried again after 30 s, doubling to 15 minutes. A round that ends without failure starts both
/// doublings again; a request answered within a round that then fails does not, so a round that pulls and is
/// refused its push still waits longer each time.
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

    /// How long to wait after a round that ended in `failure`, or `None` after one that ended without failure,
    /// which starts both doublings again.
    pub fn wait_after_round(&mut self, failure: Option<&ServerFailure>) -> Option<Duration> {
        match failure {
            Some(failure) => Some(self.wait_after(failure)),
            None => {
                self.start_again();
                None
            }
        }
    }

    /// Starts both doublings again, when the app comes to the front.
    pub fn start_again(&mut self) {
        *self = Self::default();
    }
}
