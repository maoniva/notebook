//! Timing the parts of a frame by name, for the speed measurement (`docs/architecture.md`, rule 29).
//!
//! A part is timed by running it through [`time_part`], and a part timed while another runs is recorded inside it,
//! so a part of the app can time its own part inside one of the kit's. A host takes the parts timed since it last
//! took them with [`take_timed_parts`] and writes them to its frame log.
//!
//! Only the build switch, the feature `on`, which only the speed measurement's build of `notebook-desktop` turns on,
//! times anything. With it off, [`time_part`] runs the part and nothing else, no clock is read, and no part is
//! recorded.

use std::time::Duration;

#[cfg(feature = "on")]
mod recording;
#[cfg(not(feature = "on"))]
mod switched_off;

#[cfg(feature = "on")]
pub use recording::{set_part_timing_clock, take_timed_parts, time_part};
#[cfg(not(feature = "on"))]
pub use switched_off::{set_part_timing_clock, take_timed_parts, time_part};

/// A part that was timed, in the order the parts started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPart {
    /// The part's name, as its caller gave it.
    pub name: &'static str,
    /// The name of the part this one ran inside, or `None` for a part that ran inside no other.
    pub inside: Option<&'static str>,
    /// How long the part took, on the thread's part timing clock.
    pub took: Duration,
}
