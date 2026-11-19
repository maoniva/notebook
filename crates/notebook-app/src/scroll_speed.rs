use std::collections::VecDeque;

use host_contract::HostTime;

use crate::settings::{
    MOST_SCREENS_READ_AHEAD, SCREENS_LOADED_AROUND_VIEWPORT, SCROLL_READ_AHEAD_TIME,
    SCROLL_SPEED_WINDOW,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScrollSpeed {
    frames: VecDeque<(HostTime, i64)>,
}

impl ScrollSpeed {
    pub fn follow(&mut self, time: HostTime, scrolled_distance: i64) {
        self.frames.push_back((time, scrolled_distance));
        while self
            .frames
            .front()
            .is_some_and(|(oldest, _)| oldest.0 + SCROLL_SPEED_WINDOW < time.0)
        {
            self.frames.pop_front();
        }
    }

    pub fn pixels_per_second(&self) -> f64 {
        let (Some((oldest_time, oldest)), Some((time, newest))) =
            (self.frames.front(), self.frames.back())
        else {
            return 0.0;
        };
        let seconds = time.0.saturating_sub(oldest_time.0).as_secs_f64();
        if seconds == 0.0 {
            return 0.0;
        }
        let distance = newest - oldest;
        f64::from(i32::try_from(distance).unwrap_or(if distance > 0 { i32::MAX } else { i32::MIN }))
            / seconds
    }

    pub fn screens_ahead(&self, viewport_height: u32, towards_end: bool) -> u64 {
        let speed = self.pixels_per_second();
        let ahead = if towards_end { speed } else { -speed };
        if ahead <= 0.0 || viewport_height == 0 {
            return SCREENS_LOADED_AROUND_VIEWPORT;
        }
        let screens = ahead * SCROLL_READ_AHEAD_TIME.as_secs_f64() / f64::from(viewport_height);
        let whole_screens = SCREENS_LOADED_AROUND_VIEWPORT + u64::from(screens >= 1.0);
        u64::min(whole_screens, MOST_SCREENS_READ_AHEAD)
    }
}
