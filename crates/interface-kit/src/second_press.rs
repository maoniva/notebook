use std::time::Duration;

use geometry::Point;
use host_contract::HostTime;

pub const CLICK_DISTANCE: f32 = 4.0;
pub const DOUBLE_TAP_DISTANCE: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressAt {
    pub time: HostTime,
    pub point: Point,
}

impl PressAt {
    pub fn follows(self, last: Self, double_click_interval: Duration, distance: f32) -> bool {
        self.time.0.saturating_sub(last.time.0) <= double_click_interval
            && last.is_near(self.point, distance)
    }

    pub fn is_near(self, point: Point, distance: f32) -> bool {
        (point.x - self.point.x).abs() <= distance && (point.y - self.point.y).abs() <= distance
    }
}
