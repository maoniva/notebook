//! Timing the parts of a frame by name, for the speed measurement (`docs/architecture.md`, rule 29).
//!
//! A part is timed by running it through [`time_part`], and a part timed while another runs is recorded inside it,
//! so one part can be timed inside another. [`take_timed_parts`] takes the parts finished since the last take; a part
//! still running, and every part started after it, waits for a later take. A part run through
//! [`time_part_and_its_steps`] also times each step run inside it through [`time_step`], and the steps run inside each
//! step, so that a part can show each of the many small pieces of work it is made of, such as each view a
//! pass of the layout visits; a step run anywhere else is not timed.
//!
//! Only the build switch, the feature `on`, times anything. The speed measurement's build of `notebook-desktop`
//! turns it on, and so do `livetree task verify`'s runs of the tests of `part-timing`, `interface-kit`,
//! `host-shared`, `host-linux` and `notebook-app` (rule 29). With it off, [`time_part`] runs the part and nothing
//! else, no clock is read, and no part is recorded. With it on, a test sets a fixed clock through
//! [`set_part_timing_clock`], such as `part_timing_clock_counting_reads`, which only that build has.

use std::time::Duration;

#[cfg(feature = "on")]
mod recording;
#[cfg(not(feature = "on"))]
mod switched_off;

#[cfg(feature = "on")]
pub use recording::{
    part_timing_clock_counting_reads, set_part_timing_clock, take_timed_parts, time_part,
    time_part_and_its_steps, time_step,
};
#[cfg(not(feature = "on"))]
pub use switched_off::{
    set_part_timing_clock, take_timed_parts, time_part, time_part_and_its_steps, time_step,
};

/// A part that was timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPart {
    /// The part's name, as its caller gave it: words joined by `_`, such as `stamp_values`, or the name of a timed
    /// view or of a view inside it, whose words are apart, such as `list row`, which the frame log writes with `_`
    /// for each space.
    pub name: &'static str,
    /// The name of the part this one ran inside, or `None` for a part that ran inside no other: the nearest part
    /// that started before this one and had not ended when this one started.
    pub inside: Option<&'static str>,
    /// How long the part took, on the thread's part timing clock.
    pub took: Duration,
}
