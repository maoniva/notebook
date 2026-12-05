use std::cell::{Cell, RefCell};
use std::io::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What draws a host's frames: the graphics card, or the software driver that stands in for one on the processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramesDrawnBy {
    /// The graphics card.
    GraphicsCard,
    /// The software driver.
    SoftwareDriver,
}

impl FramesDrawnBy {
    /// What draws the frames of an adapter that `is_software_driver` or not, as the renderer reports it.
    #[must_use]
    pub const fn adapter(is_software_driver: bool) -> Self {
        if is_software_driver {
            Self::SoftwareDriver
        } else {
            Self::GraphicsCard
        }
    }
}

/// What preparing the graphics card gave: what draws the frames, and how long making its `device` and then the
/// `renderer` on it took.
#[derive(Clone, Copy, Debug)]
pub struct GraphicsCardPreparation {
    /// What draws the frames.
    pub drawn_by: FramesDrawnBy,
    /// How long making the device took.
    pub device: Duration,
    /// How long making the renderer ready on the device took: making Skia's context, which compiles no pipeline until
    /// its first use.
    pub renderer: Duration,
}

/// The log a host writes for measuring: a line for each step of opening and each frame presented, with the time
/// since the program started and the wall clock.
pub struct FrameLog {
    program_started: Instant,
    program_started_unix: Option<Duration>,
    presented_frames: u64,
    frames_drawn_by: Cell<Option<FramesDrawnBy>>,
    destination: RefCell<Box<dyn Write>>,
}

impl std::fmt::Debug for FrameLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameLog")
            .field("presented_frames", &self.presented_frames)
            .finish_non_exhaustive()
    }
}

impl FrameLog {
    /// A log of the program started at `program_started`, written to standard error.
    #[must_use]
    pub fn new(program_started: Instant) -> Self {
        Self::writing_to(program_started, Box::new(std::io::stderr()))
    }

    /// A log of the program started at `program_started`, written to `destination`.
    #[must_use]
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
            frames_drawn_by: Cell::new(None),
            destination: RefCell::new(destination),
        }
    }

    /// Writes `line` as it is, or to standard error when the destination cannot be written.
    pub fn write_line(&self, line: &str) {
        let mut destination = self.destination.borrow_mut();
        if writeln!(destination, "{line}").is_err() {
            eprintln!("{line}");
        }
    }

    /// Writes the moment the program started.
    pub fn program_started(&self) {
        self.write_moment("program started", self.program_started);
    }

    /// Writes the moment `at` the app was made.
    pub fn app_made(&self, at: Instant) {
        self.write_moment("app made", at);
    }

    /// Writes the moment `at` the platform's event loop was made.
    pub fn event_loop_made(&self, at: Instant) {
        self.write_moment("event loop made", at);
    }

    /// Writes that the window opened now.
    pub fn window_opened(&self) {
        self.write_moment("window opened", Instant::now());
    }

    /// Counts a frame presented now, and writes how long the app's part and the drawing took, and, once a graphics
    /// card was made ready, whether the software driver drew it.
    pub fn frame_presented(&mut self, frame_started: Instant, frame_drawn: Instant) {
        self.presented_frames += 1;
        let presented = Instant::now();
        let drawn_by = self
            .frames_drawn_by
            .get()
            .map_or(String::new(), |drawn_by| {
                format!(
                    " software_driver={}",
                    drawn_by == FramesDrawnBy::SoftwareDriver
                )
            });
        self.write_line(&format!(
            "frame {} presented: {} app_ms={:.3} draw_ms={:.3}{drawn_by}",
            self.presented_frames,
            self.times_of(presented),
            milliseconds_between(frame_started, frame_drawn),
            milliseconds_between(frame_drawn, presented)
        ));
    }

    /// Writes a key that arrived at `arrived` and was handled by `handled`.
    pub fn key_pressed(&self, arrived: Instant, handled: Instant) {
        self.write_line(&format!(
            "key pressed: {} handled_ms={:.3}",
            self.times_of(arrived),
            milliseconds_between(arrived, handled)
        ));
    }

    /// Writes the sizes of the last frame presented: what it was drawn for, what was presented, and the window.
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

    /// Writes that the warm-up's display list numbered `number` was drawn, in the time it took, with how many kept
    /// pipelines were read so far where the host keeps them, or why it was not drawn.
    pub fn warm_up_drawn(
        &self,
        number: usize,
        drawn: Result<Duration, String>,
        kept_pipelines_read: Option<usize>,
    ) {
        let details = match drawn {
            Ok(took) => {
                let milliseconds = format!("ms={:.3}", took.as_secs_f64() * 1000.0);
                match kept_pipelines_read {
                    Some(read) => format!("{milliseconds} kept_pipelines_read={read}"),
                    None => milliseconds,
                }
            }
            Err(why) => why,
        };
        self.happening("warm-up drawn", &format!("number={number} {details}"));
    }

    /// Writes that the graphics card is ready, with what its `preparation` says, and the renderer's `details`.
    ///
    /// The field `software_driver=true|false` comes right after the times, written here whatever renderer the host
    /// draws with: `livetree task input-method` reads it there to tell frames drawn on the graphics card from frames
    /// drawn on the software driver.
    pub fn graphics_card_ready(&self, preparation: GraphicsCardPreparation, details: &str) {
        let GraphicsCardPreparation {
            drawn_by,
            device,
            renderer,
        } = preparation;
        let separator = if details.is_empty() { "" } else { " " };
        self.frames_drawn_by.set(Some(drawn_by));
        let software_driver = drawn_by == FramesDrawnBy::SoftwareDriver;
        self.happening(
            "graphics card ready",
            &format!(
                "software_driver={software_driver} {details}{separator}device_ms={:.3} renderer_ms={:.3}",
                milliseconds(device),
                milliseconds(renderer)
            ),
        );
    }

    /// Writes that `happening` happened now, with its `details`.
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
