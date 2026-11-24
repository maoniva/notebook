//! The measuring build, built only with the feature `measuring`: the app records how long each part of every frame
//! takes on the device it runs on and posts the numbers to a listener on the tailnet.
//!
//! [`configure`] turns it on before [`run`](crate::run). The scene then opens under a plain screen that offers two
//! passes: one that drives itself, feeding the app pans and scrolls and drawing test frames, and one by hand, which
//! records until Done is pressed. What is posted is numbers and labels: nothing of a library's text.

#[cfg(target_os = "ios")]
mod controller;
#[cfg(target_os = "ios")]
mod device;
mod plan;
mod posting;
mod records;

use std::cell::RefCell;

#[cfg(target_os = "ios")]
pub use controller::show_screen;
pub use plan::{
    FRAMES_OF_EACH_PART, HandStep, LinkRates, Part, Step, TestMode, kept_frame_shown,
    self_driving_steps, sliding_shift,
};
pub use posting::post_json;
pub use records::{
    FrameParts, Section, Tick, begin_section, end_section, fill_graphics_card_times,
    frames_in_section, json_of_post, json_string, note_cause, note_event_time, note_frame,
    note_frame_unchanged, note_frame_wanted, note_layout_pass, note_tick, note_touch,
    text_of_summaries,
};

/// What the measuring build is told when the program starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeasuringOptions {
    /// The listener's address on the tailnet, as `host:port`.
    pub listener: String,
    /// What names the build: its branch and commit.
    pub build: String,
    /// Starts the pass that drives itself as soon as the scene shows, with no touch, for a check in the simulator.
    pub starts_itself: bool,
}

thread_local! {
    static OPTIONS: RefCell<Option<MeasuringOptions>> = const { RefCell::new(None) };
}

/// Turns measuring on for the scene that [`run`](crate::run) opens.
pub fn configure(options: MeasuringOptions) {
    OPTIONS.with_borrow_mut(|slot| *slot = Some(options));
}

/// The options [`configure`] was given, if it was called.
#[must_use]
pub fn options() -> Option<MeasuringOptions> {
    OPTIONS.with_borrow(Clone::clone)
}
