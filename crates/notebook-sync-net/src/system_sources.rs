use std::time::{SystemTime, UNIX_EPOCH};

use notebook_sync::EngineSources;
use ring::rand::{SecureRandom, SystemRandom};
use sync_protocol::Timestamp;

/// The system's clock and random bytes, which the engine of a program takes.
#[derive(Debug)]
pub struct SystemSources {
    random: SystemRandom,
}

impl Default for SystemSources {
    fn default() -> Self {
        Self {
            random: SystemRandom::new(),
        }
    }
}

impl SystemSources {
    /// The timestamp of `time`: its whole milliseconds since the Unix epoch, the epoch for a system clock set before
    /// it, and the largest timestamp for one set past it.
    #[must_use]
    pub fn timestamp_of(time: SystemTime) -> Timestamp {
        let Ok(since_epoch) = time.duration_since(UNIX_EPOCH) else {
            return Timestamp::SMALLEST;
        };
        u64::try_from(since_epoch.as_millis())
            .ok()
            .and_then(Timestamp::new)
            .unwrap_or(Timestamp::LARGEST)
    }
}

impl EngineSources for SystemSources {
    fn now(&mut self) -> Timestamp {
        Self::timestamp_of(SystemTime::now())
    }

    fn fill_random(&mut self, bytes: &mut [u8]) {
        self.random
            .fill(bytes)
            .expect("the operating system gives random bytes");
    }
}
