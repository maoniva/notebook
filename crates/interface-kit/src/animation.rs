use geometry::Point;

mod animated;
mod glide;
mod motion;

pub use animated::AnimatedState;
pub use animated::{
    Animated, animated, current_event_time, set_current_frame_time, with_frame_time,
};
pub use glide::Glide;
pub use motion::{CoastTimes, Goal, Motion, SettleSpring};

/// The line a drag moves an animated value along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragAxis {
    /// Across: the value follows the pointer's moves right and left.
    X,
    /// Down: the value follows the pointer's moves down and up.
    Y,
}

impl DragAxis {
    pub(crate) const fn along_and_across(self, from: Point, to: Point) -> (f32, f32) {
        let (right, down) = (to.x - from.x, to.y - from.y);
        match self {
            Self::X => (right, down),
            Self::Y => (down, right),
        }
    }
}

/// Where a drag let its value go, and how fast the pointer, or the host's scroller whose pull it followed, moved then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragRelease {
    /// The value's place when it was let go.
    pub place: f64,
    /// The speed of the pointer, or of the pulled scroller, along the drag's axis, a second, over the last 100 ms of
    /// its moves. When the first and the last of those lie less than 12 ms, or less than a pixel along the axis, from
    /// each other, it is measured from the last move before them. A drag that began within those 100 ms is measured
    /// from its beginning, however short.
    pub speed: f64,
}
