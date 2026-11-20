use host_contract::ScrollerMotion;

/// Where a scroll event stands in a gesture on the trackpad, or in the momentum after it, as `AppKit`'s
/// `NSEventPhase` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollEventPhase {
    /// The event is not part of a gesture, or not part of momentum.
    Absent,
    /// Fingers touched the trackpad and may start to scroll.
    MayBegin,
    /// The gesture or the momentum began.
    Began,
    /// The gesture or the momentum moved.
    Changed,
    /// The fingers are down and still.
    Stationary,
    /// The gesture or the momentum ended.
    Ended,
    /// The gesture or the momentum was cancelled, such as when fingers lift without scrolling.
    Cancelled,
}

/// How the scroll view of the macOS host is moving, worked out from the scroll events it passes on and the end of
/// each live scroll, since `AppKit` does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScrollerMotionTracker {
    motion: Option<ScrollerMotion>,
}

impl ScrollerMotionTracker {
    /// Notes a scroll event with its gesture phase and its momentum phase.
    pub const fn scroll_event(&mut self, gesture: ScrollEventPhase, momentum: ScrollEventPhase) {
        self.motion = Some(match (gesture, momentum) {
            (
                ScrollEventPhase::MayBegin
                | ScrollEventPhase::Began
                | ScrollEventPhase::Changed
                | ScrollEventPhase::Stationary,
                _,
            ) => ScrollerMotion::Dragging,
            (ScrollEventPhase::Ended, _)
            | (
                ScrollEventPhase::Absent,
                ScrollEventPhase::MayBegin
                | ScrollEventPhase::Began
                | ScrollEventPhase::Changed
                | ScrollEventPhase::Stationary
                | ScrollEventPhase::Ended,
            ) => ScrollerMotion::Decelerating,
            (ScrollEventPhase::Cancelled, _)
            | (ScrollEventPhase::Absent, ScrollEventPhase::Absent | ScrollEventPhase::Cancelled) => {
                ScrollerMotion::Settled
            }
        });
    }

    /// Notes that the scroll view's live scroll ended: the gesture, its momentum and any bounce back are over.
    pub const fn live_scroll_ended(&mut self) {
        self.motion = Some(ScrollerMotion::Settled);
    }

    /// How the scroll view is moving now.
    #[must_use]
    pub fn motion(&self) -> ScrollerMotion {
        self.motion.unwrap_or(ScrollerMotion::Settled)
    }
}
