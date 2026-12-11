mod animated;
mod glide;
mod motion;

pub use animated::AnimatedState;
pub use animated::{
    Animated, animated, current_event_time, set_current_frame_time, with_frame_time,
};
pub use glide::Glide;
pub use motion::{CoastTimes, Goal, Motion, SettleTimes};

/// The line a drag moves an animated value along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragAxis {
    /// Across: the value follows the pointer's moves right and left.
    X,
    /// Down: the value follows the pointer's moves down and up.
    Y,
}

/// Where a drag let its value go, and how fast the pointer moved then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragRelease {
    /// The value's place when it was let go.
    pub place: f64,
    /// The pointer's speed along the drag's axis over the last 100 ms of its moves, a second.
    pub speed: f64,
}
