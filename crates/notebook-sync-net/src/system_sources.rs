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

impl EngineSources for SystemSources {
    fn now(&mut self) -> Timestamp {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Timestamp::new(u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or_default()
    }

    fn fill_random(&mut self, bytes: &mut [u8]) {
        self.random
            .fill(bytes)
            .expect("the operating system gives random bytes");
    }
}
