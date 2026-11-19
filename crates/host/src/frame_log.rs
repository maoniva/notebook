use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub struct FrameLog {
    program_started: Instant,
    program_started_unix: Option<Duration>,
    presented_frames: u64,
}

impl FrameLog {
    pub fn new(program_started: Instant) -> Self {
        let now = Instant::now();
        let program_started_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since_epoch| since_epoch.checked_sub(now.duration_since(program_started)));
        Self {
            program_started,
            program_started_unix,
            presented_frames: 0,
        }
    }

    pub fn program_started(&self) {
        self.write_moment("program started", self.program_started);
    }

    pub fn app_made(&self, at: Instant) {
        self.write_moment("app made", at);
    }

    pub fn event_loop_made(&self, at: Instant) {
        self.write_moment("event loop made", at);
    }

    pub fn window_opened(&self) {
        self.write_moment("window opened", Instant::now());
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
            "frame {} presented: {} app_ms={:.3} image_ms={:.3} present_ms={:.3}",
            self.presented_frames,
            self.times_of(presented),
            milliseconds_between(frame_started, frame_drawn),
            milliseconds_between(frame_drawn, image_drawn),
            milliseconds_between(image_drawn, presented)
        );
    }

    #[cfg(target_os = "ios")]
    pub fn scroller_moved(&self, details: &str) {
        eprintln!(
            "scroller moved: {} {details}",
            self.times_of(Instant::now())
        );
    }

    #[cfg(target_os = "ios")]
    pub fn scroller_set(&self, details: &str) {
        eprintln!("scroller set: {} {details}", self.times_of(Instant::now()));
    }

    fn write_moment(&self, moment: &str, at: Instant) {
        eprintln!("{moment}: {}", self.times_of(at));
    }

    fn times_of(&self, at: Instant) -> String {
        let since_start = at.saturating_duration_since(self.program_started);
        let unix = self
            .program_started_unix
            .map_or(Duration::ZERO, |started| started + since_start);
        format!(
            "since_start_ms={:.3} unix_ms={:.3}",
            milliseconds(since_start),
            milliseconds(unix)
        )
    }
}

fn milliseconds_between(earlier: Instant, later: Instant) -> f64 {
    milliseconds(later.saturating_duration_since(earlier))
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}
