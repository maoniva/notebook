use std::cell::RefCell;
use std::io::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use drawing_vello::PreparationTimes;

pub struct FrameLog {
    program_started: Instant,
    program_started_unix: Option<Duration>,
    presented_frames: u64,
    destination: RefCell<Box<dyn Write>>,
}

impl FrameLog {
    pub fn new(program_started: Instant) -> Self {
        Self::writing_to(program_started, Box::new(std::io::stderr()))
    }

    pub fn writing_to(program_started: Instant, destination: Box<dyn Write>) -> Self {
        let now = Instant::now();
        let program_started_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|since_epoch| since_epoch.checked_sub(now.duration_since(program_started)));
        Self {
            program_started,
            program_started_unix,
            presented_frames: 0,
            destination: RefCell::new(destination),
        }
    }

    pub fn write_line(&self, line: &str) {
        let mut destination = self.destination.borrow_mut();
        if writeln!(destination, "{line}").is_err() {
            eprintln!("{line}");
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

    pub fn frame_presented(&mut self, frame_started: Instant, frame_drawn: Instant) {
        self.presented_frames += 1;
        let presented = Instant::now();
        self.write_line(&format!(
            "frame {} presented: {} app_ms={:.3} draw_ms={:.3}",
            self.presented_frames,
            self.times_of(presented),
            milliseconds_between(frame_started, frame_drawn),
            milliseconds_between(frame_drawn, presented)
        ));
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub fn key_pressed(&self, arrived: Instant, handled: Instant) {
        self.write_line(&format!(
            "key pressed: {} handled_ms={:.3}",
            self.times_of(arrived),
            milliseconds_between(arrived, handled)
        ));
    }

    #[cfg(target_os = "linux")]
    pub fn frame_sizes(&self, drawn_for: (u32, u32), presented: (u32, u32), window: (u32, u32)) {
        let size = |(width, height): (u32, u32)| format!("{width}x{height}");
        self.write_line(&format!(
            "frame {} sizes: drawn_for={} presented={} window={}",
            self.presented_frames,
            size(drawn_for),
            size(presented),
            size(window)
        ));
    }

    pub fn graphics_card_ready(&self, times: PreparationTimes, details: &str) {
        let separator = if details.is_empty() { "" } else { " " };
        self.happening(
            "graphics card ready",
            &format!(
                "{details}{separator}device_ms={:.3} shaders_ms={:.3}",
                milliseconds(times.device),
                milliseconds(times.shaders)
            ),
        );
    }

    pub fn happening(&self, happening: &str, details: &str) {
        self.write_line(&format!(
            "{happening}: {} {details}",
            self.times_of(Instant::now())
        ));
    }

    fn write_moment(&self, moment: &str, at: Instant) {
        self.write_line(&format!("{moment}: {}", self.times_of(at)));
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
