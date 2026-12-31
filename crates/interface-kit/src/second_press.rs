use std::time::Duration;

use geometry::Point;
use host_contract::HostTime;

pub const CLICK_DISTANCE: f32 = 4.0;

/// When and where a pointer was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerAt {
    /// The time.
    pub time: HostTime,
    /// Where it was then.
    pub point: Point,
}

impl PointerAt {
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
