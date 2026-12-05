//! The measuring build's records, built on every platform so that they are tested on Linux.

#[cfg(all(feature = "measuring", target_os = "ios"))]
mod controller;
#[cfg(all(feature = "measuring", target_os = "ios"))]
mod device;
mod plan;
mod posting;
mod records;
mod summary;

use std::cell::RefCell;
use std::time::Instant;

#[cfg(all(feature = "measuring", target_os = "ios"))]
pub(crate) use controller::show_screen;
pub use plan::{
    FRAMES_OF_EACH_PART, HandStep, LinkRates, Part, Step, TYPED_LINE, TestMode, TypedKey,
    back_and_forth, kept_frame_shown, self_driving_steps, sliding_shift, typed_keys,
};
pub use posting::post_json;
pub use records::{
    FrameParts, FrameTimes, Section, SectionKind, Tick, begin_section, cold_open_ms, end_section,
    fill_drawing_times, frames_in_section, note_cause, note_event_time, note_finished_frames,
    note_frame, note_frame_unchanged, note_frame_wanted, note_layout_pass, note_program_started,
    note_tick, note_touch,
};
pub use summary::{
    FrameBudgetMeasurements, frame_budget_measurements, json_of_post, json_string,
    text_of_summaries,
};

/// What the measuring build is told when the program starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuringOptions {
    /// The listener's address, as `host:port`.
    pub listener: String,
    /// What names the build: its branch and commit.
    pub build: String,
    /// Starts the pass that drives itself as soon as the scene shows, with no touch, for a run in the simulator.
    pub starts_itself: bool,
    /// The arrangement for a first use the program was started with, by its name, for the posts to say.
    pub first_use: String,
    /// When the program started, for the time to its first frame presented.
    pub program_started: Instant,
}

thread_local! {
    static OPTIONS: RefCell<Option<MeasuringOptions>> = const { RefCell::new(None) };
}

/// Turns measuring on for the scene that [`run`](crate::run) opens: it opens under the measuring screen, which offers
/// a pass that drives the app itself and one by hand, and posts what they record to the listener.
pub fn configure(options: MeasuringOptions) {
    note_program_started(options.program_started);
    OPTIONS.with_borrow_mut(|slot| *slot = Some(options));
}

/// The options [`configure`] was given, if it was called.
#[must_use]
pub fn options() -> Option<MeasuringOptions> {
    OPTIONS.with_borrow(Clone::clone)
}
