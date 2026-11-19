use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct FrameLog {
    started: Instant,
    presented_frames: u64,
}

impl FrameLog {
    pub const fn new(started: Instant) -> Self {
        Self {
            started,
            presented_frames: 0,
        }
    }

    pub fn window_opened(&self) {
        eprintln!(
            "window opened: since_start_ms={:.3} unix_ms={:.3}",
            milliseconds_since(self.started, Instant::now()),
            unix_milliseconds()
        );
    }

    pub fn frame_presented(
        &mut self,
        frame_started: Instant,
        frame_drawn: Instant,
        image_drawn: Instant,
    ) {
        self.presented_frames += 1;
        let presented = Instant::now();
        eprintln!(
            "frame {} presented: since_start_ms={:.3} unix_ms={:.3} app_ms={:.3} image_ms={:.3} present_ms={:.3}",
            self.presented_frames,
            milliseconds_since(self.started, presented),
            unix_milliseconds(),
            milliseconds_since(frame_started, frame_drawn),
            milliseconds_since(frame_drawn, image_drawn),
            milliseconds_since(image_drawn, presented)
        );
    }
}

fn milliseconds_since(earlier: Instant, later: Instant) -> f64 {
    later.duration_since(earlier).as_secs_f64() * 1000.0
}

fn unix_milliseconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}
