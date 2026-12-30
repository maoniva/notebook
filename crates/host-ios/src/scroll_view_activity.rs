use host_contract::ScrollerMotion;
use host_shared::AppActivity;

/// What the iOS host's scroll view is busy with, as far as its warm-up goes (`host_shared::WarmUp`).
///
/// A warm-up step draws off the screen on the graphics card and blocks the main thread while it does, so the host
/// takes one only while nothing waits for a frame: the app wants none and none is owed, no finger or deceleration
/// waits for the next refresh ([`ScrollViewMotion`]), and frames are not held back. Frames are held back while the
/// scene is in the background, where iOS lets no app use the graphics card, and before the renderer is ready.
///
/// It is public so that its rule is tested on Linux, where the host's `UIKit` half is not built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollViewActivity {
    /// Whether the app wants a frame drawn or a layout pass.
    pub frame_or_layout_wanted: bool,
    /// Whether a frame is owed, so that what the app last laid out is not yet shown.
    pub frame_owed: bool,
    /// Whether frames are held back, because the scene cannot be seen or the graphics card is not ready.
    pub frames_held_back: bool,
    /// Whether a menu, an alert or a day picker of the platform's waits to open or is open.
    pub shown_by_platform: ShownByPlatformPresence,
    /// What moves the scroll view, its children or the toolbar.
    pub motion: ScrollViewMotion,
}

/// Whether the platform has a menu, an alert or a day picker of the app's to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownByPlatformPresence {
    /// None waits and none is open.
    None,
    /// One waits to open or is open.
    WaitingOrOpen,
}

/// What a finger or a deceleration moves in the iOS host's scroll view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollViewMotion {
    /// How the scroll view itself moves.
    pub scroll_view: ScrollerMotion,
    /// Whether a child scroll view, such as the strip of sidebars or a sidebar's list, is held, dragged or
    /// decelerates.
    pub child_held_or_moving: bool,
    /// Whether a finger rests on the toolbar.
    pub toolbar_holds_finger: bool,
}

impl ScrollViewMotion {
    #[must_use]
    const fn settled(self) -> bool {
        matches!(self.scroll_view, ScrollerMotion::Settled)
            && !self.child_held_or_moving
            && !self.toolbar_holds_finger
    }
}

const NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN: bool = false;

impl ScrollViewActivity {
    /// What the app waits for, for [`host_shared::WarmUp::steps_now`]. The iOS host's wakes are run loop timers,
    /// which fire on their own between steps, so none is ever found due.
    #[must_use]
    pub const fn app_activity(self) -> AppActivity {
        AppActivity {
            frame_or_layout_wanted: self.frame_or_layout_wanted
                || self.frame_owed
                || self.frames_held_back
                || !self.motion.settled(),
            wake_due: NO_WAKE_IS_DUE_AS_RUN_LOOP_TIMERS_FIRE_ON_THEIR_OWN,
            shown_by_platform_open: matches!(
                self.shown_by_platform,
                ShownByPlatformPresence::WaitingOrOpen
            ),
        }
    }
}
