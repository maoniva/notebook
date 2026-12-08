//! Timing the parts of a frame by name, for the speed measurement (`docs/architecture.md`, rule 29).
//!
//! A part is timed by running it through [`time_part`], and a part timed while another runs is recorded inside it,
//! so one part can be timed inside another. [`take_timed_parts`] takes the parts finished since the last take; a part
//! still running, and every part started after it, waits for a later take.
//!
//! Only the build switch, the feature `on`, times anything. The speed measurement's build of `notebook-desktop`
//! turns it on, and so does `livetree task verify`'s run of `interface-kit`'s tests, through the kit's feature
//! `part-timing`. With it off, [`time_part`] runs the part and nothing else, no clock is read, and no part is
//! recorded.

use std::cell::Cell;
use std::time::Duration;

#[cfg(feature = "on")]
mod recording;
#[cfg(not(feature = "on"))]
mod switched_off;

#[cfg(feature = "on")]
pub use recording::{set_part_timing_clock, take_timed_parts, time_part};
#[cfg(not(feature = "on"))]
pub use switched_off::{set_part_timing_clock, take_timed_parts, time_part};

/// A part that was timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPart {
    /// The part's name, as its caller gave it.
    pub name: &'static str,
    /// The name of the part this one ran inside, or `None` for a part that ran inside no other: the nearest part
    /// that started before this one and had not ended when this one started.
    pub inside: Option<&'static str>,
    /// How long the part took, on the thread's part timing clock.
    pub took: Duration,
}

thread_local! {
    static CLOCK_READS: Cell<u64> = const { Cell::new(0) };
}

/// A part timing clock for tests, to give [`set_part_timing_clock`].
///
/// Each read on a thread moves it on a millisecond, so a part with no part timed inside it takes 1 ms, and a part
/// takes 1 ms more for each read inside it.
#[must_use]
pub fn clock_counting_reads_a_millisecond_each() -> Duration {
    let reads = CLOCK_READS.get() + 1;
    CLOCK_READS.set(reads);
    Duration::from_millis(reads)
}
