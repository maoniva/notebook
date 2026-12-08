use std::time::Duration;

use crate::TimedPart;

/// Runs `part`. With part timing off, nothing is timed or recorded.
pub fn time_part<R>(_name: &'static str, part: impl FnOnce() -> R) -> R {
    part()
}

/// Runs `part`. With part timing off, nothing is timed or recorded.
pub fn time_part_and_its_steps<R>(_name: &'static str, part: impl FnOnce() -> R) -> R {
    part()
}

/// Runs `step`. With part timing off, nothing is timed or recorded.
pub fn time_step<R>(_name: &'static str, step: impl FnOnce() -> R) -> R {
    step()
}

/// The parts timed since the last call: none, with part timing off.
#[must_use]
pub const fn take_timed_parts() -> Vec<TimedPart> {
    Vec::new()
}

/// Does nothing, since with part timing off no clock is read.
///
/// It is here so that the crate has one interface for timing with the switch on or off; the clock its tests read is
/// in the switched-on build alone.
pub const fn set_part_timing_clock(_clock: fn() -> Duration) {}
