use sync_protocol::Timestamp;

/// Where the engine takes the time and random bytes from: the system's in a program, and a fixed clock and a seeded
/// source in a test, so that a test makes the same library ids, keys and nonces every run.
pub trait EngineSources: Send {
    /// The time now.
    fn now(&mut self) -> Timestamp;

    /// Fills `bytes` with random bytes.
    fn fill_random(&mut self, bytes: &mut [u8]);
}
