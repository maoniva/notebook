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

/// How long each part of drawing a frame onto layers that present with the platform's transaction took on the main
/// thread, each summed over the layers drawn onto.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerDrawingParts {
    /// Waiting for a layer to give its next drawable.
    pub waiting_for_drawables: Duration,
    /// Making the graphics card's commands and handing them over, which compiles a program at its first use.
    pub drawing_commands: Duration,
    /// Waiting until the graphics card has scheduled the commands.
    pub waiting_until_scheduled: Duration,
}

/// The clocks a frame log reads: the program's monotonic clock, which times its moments, and the wall clock, which
/// places them in Unix time.
pub trait FrameLogClocks {
    /// Now on the monotonic clock.
    fn now(&self) -> Instant;
    /// Now on the wall clock, as time since the Unix epoch, or `None` when the wall clock is before it.
    fn since_unix_epoch(&self) -> Option<Duration>;
}

struct SystemClocks;

impl FrameLogClocks for SystemClocks {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn since_unix_epoch(&self) -> Option<Duration> {
        SystemTime::now().duration_since(UNIX_EPOCH).ok()
    }
}

/// The log a host writes for measuring: a line for each step of opening and each frame presented, with the time
/// since the program started and the wall clock.
///
/// A moment's wall clock time is the wall clock read as its line is written, less how long ago the moment was on the
/// monotonic clock. So a moment and a line its caller times on the wall clock, such as the start of Select All in
/// `cargo xtask speed typing`, keep the order they happened in while the wall clock does not step, which a wall clock
/// time counted on from the program's start does not: the monotonic clock falls behind the wall clock over a run, by
/// about 0.5 ms on the Mac (#502). Since each line reads the wall clock, a step of it between two lines moves one
/// against the other: the time between two moments of the program is the difference of their times since it
/// started.
/// `cargo xtask speed cold-open` takes its steps that way, so when the wall clock steps during a launch they no longer
/// add up to its total, which is held to the wall clock time the launch started.
pub struct FrameLog {
    program_started: Instant,
    clocks: Box<dyn FrameLogClocks>,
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
        Self::writing_on_clocks(program_started, destination, Box::new(SystemClocks))
    }

    /// A log of the program started at `program_started`, written to `destination`, on `clocks`.
    #[must_use]
    pub fn writing_on_clocks(
        program_started: Instant,
        destination: Box<dyn Write>,
        clocks: Box<dyn FrameLogClocks>,
    ) -> Self {
        Self {
            program_started,
            clocks,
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
        self.write_moment("window opened", self.clocks.now());
    }

    /// Counts a frame presented now, and writes how long the app's part and the drawing took, and, once a graphics
    /// card was made ready, whether the software driver drew it.
    pub fn frame_presented(&mut self, frame_started: Instant, frame_drawn: Instant) {
        self.presented_frames += 1;
        let presented = self.clocks.now();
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

    /// Writes the parts this thread finished timing since this was last called, or since the program started, taken
    /// with `part_timing::take_timed_parts`, as one line right after the `frame N presented` of the frame last
    /// presented, or nothing when there are none, as with part timing switched off:
    ///
    /// `frame N parts: since_start_ms=<ms> unix_ms=<ms> <place>_ms=<ms> <place>_ms=<ms> ...`
    ///
    /// Its times are those of the moment the line is written, not of the frame or of any part. The Linux host and
    /// `host-driving`'s Linux driven window call it after each frame they present, so the parts of frame N are those
    /// timed since frame N-1 was presented, such as those of a key handled between the two, whose `key pressed` line
    /// comes before this one. A frame not presented writes no line, so its parts are written with the next frame
    /// presented. They are written in the order they started, a part that ran more than once, such as each
    /// `stamp_values`, once for each run. A part's place is its name as its caller gave it, each space written as `_`,
    /// after the name of the part it ran directly inside and a `/` when there is one, such as
    /// `stamp_values/notebook_view` for a named part inside a stamp: only the direct one, so a part two deep is
    /// placed after its parent's name alone, and which run of that name it is cannot always be told, as when a part
    /// runs inside a part of the same name. Each time is in milliseconds with three decimals.
    pub fn frame_parts_timed(&self) {
        let parts = part_timing::take_timed_parts();
        if parts.is_empty() {
            return;
        }
        let places_and_times: Vec<String> = parts
            .iter()
            .map(|part| {
                let name = spaces_as_underscores(part.name);
                let place = part.inside.map_or_else(
                    || name.clone(),
                    |inside| format!("{}/{name}", spaces_as_underscores(inside)),
                );
                format!("{place}_ms={:.3}", milliseconds(part.took))
            })
            .collect();
        self.write_line(&format!(
            "frame {} parts: {} {}",
            self.presented_frames,
            self.times_of(self.clocks.now()),
            places_and_times.join(" ")
        ));
    }

    /// Writes how many stretches of its display list the frame last presented was drawn in, each onto a surface of its
    /// own with a view of the platform's between, and how long splitting the list took.
    pub fn frame_stretches(&self, drawn: usize, splitting: Duration) {
        self.write_line(&format!(
            "frame {} stretches: drawn={drawn} split_ms={:.3}",
            self.presented_frames,
            milliseconds(splitting)
        ));
    }

    /// Writes how long each part of drawing the frame last presented onto its layers took.
    pub fn frame_drawing_parts(&self, parts: LayerDrawingParts) {
        self.write_line(&format!(
            "frame {} drawing: drawables_ms={:.3} commands_ms={:.3} scheduled_ms={:.3}",
            self.presented_frames,
            milliseconds(parts.waiting_for_drawables),
            milliseconds(parts.drawing_commands),
            milliseconds(parts.waiting_until_scheduled)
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
            self.times_of(self.clocks.now())
        ));
    }

    fn write_moment(&self, moment: &str, at: Instant) {
        self.write_line(&format!("{moment}: {}", self.times_of(at)));
    }

    fn times_of(&self, at: Instant) -> String {
        let since_start = at.saturating_duration_since(self.program_started);
        let since_at = self.clocks.now().saturating_duration_since(at);
        let unix = self
            .clocks
            .since_unix_epoch()
            .and_then(|now| now.checked_sub(since_at))
            .unwrap_or(Duration::ZERO);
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

fn spaces_as_underscores(name: &str) -> String {
    name.replace(' ', "_")
}
