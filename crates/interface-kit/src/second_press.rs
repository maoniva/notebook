use std::time::Duration;

use geometry::Point;
use host_contract::HostTime;

pub const CLICK_DISTANCE: f32 = 4.0;

/// A moment of a press or a touch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressAt {
    /// When it was.
    pub time: HostTime,
    /// Where the pointer was then.
    pub point: Point,
}

impl PressAt {
    pub(crate) fn follows(
        self,
        last: Self,
        double_click_interval: Duration,
        distance: f32,
    ) -> bool {
        self.time.0.saturating_sub(last.time.0) <= double_click_interval
            && last.is_near(self.point, distance)
    }

    pub(crate) fn is_near(self, point: Point, distance: f32) -> bool {
        self.point.distance_to(point) <= distance
    }
}
