use std::time::Duration;

use geometry::{pixels_from_whole, whole_pixels_toward_zero};
use host_contract::HostTime;

use crate::list_dragging::LIST_DRAG_SCROLL_EDGE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slide {
    pub from: i64,
    pub to: i64,
    pub since: HostTime,
    pub taking: Duration,
}

impl Slide {
    pub fn at(&self, time: HostTime) -> i64 {
        let elapsed = time.0.saturating_sub(self.since.0);
        if elapsed >= self.taking {
            return self.to;
        }
        let travelled = i128::from(self.to - self.from)
            * i128::try_from(elapsed.as_micros()).unwrap_or(0)
            / i128::try_from(self.taking.as_micros()).unwrap_or(1).max(1);
        self.from + i64::try_from(travelled).unwrap_or(0)
    }

    pub fn is_done(&self, time: HostTime) -> bool {
        self.from == self.to || time.0.saturating_sub(self.since.0) >= self.taking
    }
}

pub fn remaining(start: f32, progress: Duration, taking: Duration) -> f32 {
    let left = taking.saturating_sub(progress).as_micros();
    let whole_start = i128::from(whole_pixels_toward_zero(start));
    let now = whole_start * i128::try_from(left).unwrap_or(0)
        / i128::try_from(taking.as_micros()).unwrap_or(1).max(1);
    pixels_from_whole(i32::try_from(now).unwrap_or(0))
}

pub fn whole(pixels: i64) -> f32 {
    pixels_from_whole(i32::try_from(pixels).unwrap_or(0))
}

pub fn distance_into_edge(y: f32, viewport_height: u32) -> f32 {
    let height = pixels_from_whole(i32::try_from(viewport_height).unwrap_or(i32::MAX));
    let edge = LIST_DRAG_SCROLL_EDGE.min(height / 4.0);
    if y < edge {
        y - edge
    } else if y > height - edge {
        y - (height - edge)
    } else {
        0.0
    }
}
