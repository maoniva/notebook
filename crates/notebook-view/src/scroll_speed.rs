use std::collections::VecDeque;
use std::time::Duration;

/// The most screens read ahead on the side the viewport scrolls to.
pub const MOST_SCREENS_READ_AHEAD: u64 = 2;

const SCREENS_LOADED_AROUND_VIEWPORT: u64 = 1;
const SPEED_WINDOW: Duration = Duration::from_millis(100);
const READ_AHEAD_TIME: Duration = Duration::from_millis(100);

/// How fast the viewport scrolls, over the frames of the last tenth of a second, and how far to read ahead for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScrollSpeed {
    frames: VecDeque<(Duration, i64)>,
}

impl ScrollSpeed {
    /// The viewport has scrolled `scrolled_distance` in all at `time` on the host's clock, as a frame is drawn.
    pub fn follow(&mut self, time: Duration, scrolled_distance: i64) {
        self.frames.push_back((time, scrolled_distance));
        while self
            .frames
            .front()
            .is_some_and(|(oldest, _)| *oldest + SPEED_WINDOW < time)
        {
            self.frames.pop_front();
        }
    }

    fn pixels_per_second(&self) -> f64 {
        let (Some((oldest_time, oldest)), Some((time, newest))) =
            (self.frames.front(), self.frames.back())
        else {
            return 0.0;
        };
        let seconds = time.saturating_sub(*oldest_time).as_secs_f64();
        if seconds == 0.0 {
            return 0.0;
        }
        let distance = newest - oldest;
        f64::from(i32::try_from(distance).unwrap_or(if distance > 0 { i32::MAX } else { i32::MIN }))
            / seconds
    }

    /// How many screens past the viewport to have loaded towards the notebook's end, or its start.
    #[must_use]
    pub fn screens_ahead(&self, viewport_height: u32, towards_end: bool) -> u64 {
        let speed = self.pixels_per_second();
        let ahead = if towards_end { speed } else { -speed };
        if ahead <= 0.0 || viewport_height == 0 {
            return SCREENS_LOADED_AROUND_VIEWPORT;
        }
        let screens = ahead * READ_AHEAD_TIME.as_secs_f64() / f64::from(viewport_height);
        let whole_screens = SCREENS_LOADED_AROUND_VIEWPORT + u64::from(screens >= 1.0);
        u64::min(whole_screens, MOST_SCREENS_READ_AHEAD)
    }
}
