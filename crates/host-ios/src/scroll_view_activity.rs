use host_shared::AppActivity;

/// What the iOS host's scroll view is busy with, as far as its warm-up goes (`host_shared::WarmUp`).
///
/// A warm-up step draws off the screen on the graphics card and blocks the main thread while it does, so the host
/// takes one only while nothing waits for a frame: the app wants none and none is owed, the scroll view is settled,
/// so no finger or deceleration waits for its next refresh, and frames are not held back. Frames are held back while
/// the scene is in the background, where iOS lets no app use the graphics card, and before the renderer is ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollViewActivity {
    /// Whether the app wants a layout pass.
    pub host_wants_layout: bool,
    /// Whether the app wants a frame drawn.
    pub host_wants_frame: bool,
    /// Whether a frame is owed, so that what the app last laid out is not yet shown.
    pub frame_owed: bool,
    /// Whether frames are held back, because the scene cannot be seen or the graphics card is not ready.
    pub frames_held_back: bool,
    /// Whether the scroll view is dragged or decelerates.
    pub scroll_view_moving: bool,
}

const NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN: bool = false;

impl ScrollViewActivity {
    /// What the app waits for, for [`host_shared::WarmUp::steps_now`]. The iOS host's wakes are run loop timers,
    /// which fire on their own between steps, so none is ever found due.
    #[must_use]
    pub const fn app_activity(self) -> AppActivity {
        AppActivity {
            frame_or_layout_wanted: self.host_wants_layout
                || self.host_wants_frame
                || self.frame_owed
                || self.frames_held_back
                || self.scroll_view_moving,
            wake_due: NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN,
        }
    }
}
