use std::path::Path;
use std::time::Duration;

/// How far a scenario has moved the app's clock on: the whole seconds `file` holds.
///
/// A check of a long time away then waits a moment. The clock is not moved on while there is no such file or it holds
/// no number of seconds.
#[must_use]
pub fn clock_moved_on(file: &Path) -> Duration {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|seconds| seconds.trim().parse().ok())
        .map_or(Duration::ZERO, Duration::from_secs)
}
