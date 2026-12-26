use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use drawing::KeptImageCounts;
use host_ios::FrameTimes;

const NO_CAUSE: &str = "other";

/// What a section measures, which says whether it counts toward the frame budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionKind {
    /// The app's own frames, as the pass that drives itself makes it draw them: a pan, a scroll or typing.
    App,
    /// The app's own frames while the person does what a step of the pass by hand asks.
    ByHand,
    /// Skia's test draws in place of the app's frames.
    TestDraw,
    /// A pass over a scenario of frame layers before those measured, for what is done once.
    NotMeasured,
}

impl SectionKind {
    /// The kind in words, as a post names it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::ByHand => "by hand",
            Self::TestDraw => "test draw",
            Self::NotMeasured => "not measured",
        }
    }
}

/// One frame presented while a section recorded, with each part in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameParts {
    /// When it was presented, since the recorder started.
    pub at_ms: f64,
    /// What asked for it: a touch, a scroll, a wake, or a test draw.
    pub cause: &'static str,
    /// The events the host passed the app since the frame before.
    pub events_ms: f64,
    /// The app's part: building the display list.
    pub app_part_ms: f64,
    /// Drawing with Skia and presenting, on the main thread.
    pub drawing_on_main_thread_ms: f64,
    /// The whole layout pass the frame was drawn in.
    pub layout_pass_ms: Option<f64>,
    /// The display link's time for the refresh that fed the frame, and how long that refresh lasts.
    pub tick: Option<(f64, f64)>,
    /// The frame's drawing, the main thread and the graphics card together, from the start of drawing it to the
    /// graphics card finishing it, once [`Recorder::fill_drawing_times`] has found it reported; infinite for a frame whose
    /// finishing the graphics card never reports.
    pub drawing_ms: Option<f64>,
    /// What it did with the images the renderer keeps, once the host said so.
    pub kept_images: Option<KeptImageCounts>,
    /// The frame's place among every frame presented, by which its drawing time is found.
    pub presented_number: u64,
}

/// One refresh the pass's display link called, with what the host did until the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// The display link's time for the refresh, in milliseconds.
    pub at_ms: f64,
    /// How long the refresh lasts: until the display link's target time.
    pub refresh_ms: f64,
    /// Whether a layout pass wanted a frame that differs from the one on screen.
    pub frame_wanted: bool,
    /// Whether a frame was presented.
    pub frame_presented: bool,
}

/// What was recorded between [`Recorder::begin_section`] and [`Recorder::end_section`].
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// What was measured, in words.
    pub label: String,
    /// What kind of frames it holds.
    pub kind: SectionKind,
    /// When it began and ended, since the recorder started.
    pub span_ms: (f64, f64),
    /// Each frame presented.
    pub frames: Vec<FrameParts>,
    /// Each refresh the pass's display link called.
    pub ticks: Vec<Tick>,
    /// The platform's time of each touch event that reached the host, in milliseconds.
    pub touches_ms: Vec<f64>,
}

/// What the measuring build records of the frames the host draws, against a clock it is given: each time it notes is
/// a time passed in, so that a test fixes it.
#[derive(Debug)]
pub struct Recorder {
    epoch: Instant,
    program_started: Option<Instant>,
    first_frame_ms: Option<f64>,
    section: Option<Section>,
    cause: &'static str,
    events: Duration,
    tick: Option<(f64, f64)>,
    frame_in_layout_pass: bool,
    presented: u64,
    awaiting_graphics_card: VecDeque<u64>,
    drawings: HashMap<u64, f64>,
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

impl Recorder {
    /// A recorder whose times count from `epoch`.
    #[must_use]
    pub fn new(epoch: Instant) -> Self {
        Self {
            epoch,
            program_started: None,
            first_frame_ms: None,
            section: None,
            cause: NO_CAUSE,
            events: Duration::ZERO,
            tick: None,
            frame_in_layout_pass: false,
            presented: 0,
            awaiting_graphics_card: VecDeque::new(),
            drawings: HashMap::new(),
        }
    }

    fn since_epoch_ms(&self, now: Instant) -> f64 {
        milliseconds(now.saturating_duration_since(self.epoch))
    }

    /// Notes that the program started `at`, for the time to its first frame presented.
    pub const fn note_program_started(&mut self, at: Instant) {
        self.program_started = Some(at);
    }

    /// The time from the program starting to its first frame presented, in milliseconds, once both are noted.
    #[must_use]
    pub const fn cold_open_ms(&self) -> Option<f64> {
        self.first_frame_ms
    }

    /// Starts recording a section named `label`, of frames of `kind`, at `now`, ending one that still records.
    pub fn begin_section(&mut self, label: &str, kind: SectionKind, now: Instant) {
        let at = self.since_epoch_ms(now);
        self.events = Duration::ZERO;
        self.tick = None;
        self.cause = NO_CAUSE;
        self.section = Some(Section {
            label: label.to_owned(),
            kind,
            span_ms: (at, at),
            frames: Vec::new(),
            ticks: Vec::new(),
            touches_ms: Vec::new(),
        });
    }

    /// Ends the section that records at `now` and gives it, or `None` when none does.
    #[must_use]
    pub fn end_section(&mut self, now: Instant) -> Option<Section> {
        let mut section = self.section.take()?;
        section.span_ms.1 = self.since_epoch_ms(now);
        Some(section)
    }

    /// How many frames the section that records holds so far.
    #[must_use]
    pub fn frames_in_section(&self) -> usize {
        self.section
            .as_ref()
            .map_or(0, |section| section.frames.len())
    }

    /// Names what asks for the next frame.
    pub const fn note_cause(&mut self, cause: &'static str) {
        self.cause = cause;
    }

    /// Adds `spent` to the events of the next frame.
    pub fn note_event_time(&mut self, spent: Duration) {
        self.events += spent;
    }

    /// Notes a refresh of the pass's display link: its time and the time of the refresh after it, in seconds.
    pub fn note_tick(&mut self, timestamp: f64, target_timestamp: f64) {
        let tick = (timestamp * 1000.0, (target_timestamp - timestamp) * 1000.0);
        self.tick = Some(tick);
        if let Some(section) = self.section.as_mut() {
            section.ticks.push(Tick {
                at_ms: tick.0,
                refresh_ms: tick.1,
                frame_wanted: false,
                frame_presented: false,
            });
        }
    }

    fn last_tick(&mut self) -> Option<&mut Tick> {
        self.section
            .as_mut()
            .and_then(|section| section.ticks.last_mut())
    }

    /// Notes that a layout pass wants a frame, for the refresh the display link last called.
    pub fn note_frame_wanted(&mut self) {
        if let Some(tick) = self.last_tick() {
            tick.frame_wanted = true;
        }
    }

    /// Notes that the frame a layout pass wanted is the one on screen already, so none was owed for it.
    pub fn note_frame_unchanged(&mut self) {
        if let Some(tick) = self.last_tick() {
            tick.frame_wanted = tick.frame_presented;
        }
    }

    /// Notes a touch event the platform timed at `timestamp` seconds.
    pub fn note_touch(&mut self, timestamp: f64) {
        if let Some(section) = self.section.as_mut() {
            section.touches_ms.push(timestamp * 1000.0);
        }
    }

    /// Notes a frame drawn in `times`, ending at `now`, which is recorded when it was `presented` and a section
    /// records.
    ///
    /// Every frame presented waits for the graphics card's report of it, in order, whether a section records or not.
    pub fn note_frame(&mut self, times: FrameTimes, presented: bool, now: Instant) {
        let cause = std::mem::replace(&mut self.cause, NO_CAUSE);
        let events = std::mem::take(&mut self.events);
        let tick = self.tick.take();
        if !presented {
            return;
        }
        if self.first_frame_ms.is_none()
            && let Some(started) = self.program_started
        {
            self.first_frame_ms = Some(milliseconds(now.saturating_duration_since(started)));
        }
        self.presented += 1;
        let presented_number = self.presented;
        self.awaiting_graphics_card.push_back(presented_number);
        let at_ms = self.since_epoch_ms(now);
        let Some(section) = self.section.as_mut() else {
            return;
        };
        if let Some(tick) = section.ticks.last_mut() {
            tick.frame_wanted = true;
            tick.frame_presented = true;
        }
        section.frames.push(FrameParts {
            at_ms,
            cause,
            events_ms: milliseconds(events),
            app_part_ms: milliseconds(times.app_part),
            drawing_on_main_thread_ms: milliseconds(times.drawing_on_main_thread),
            layout_pass_ms: None,
            tick,
            drawing_ms: None,
            kept_images: None,
            presented_number,
        });
        self.frame_in_layout_pass = true;
    }

    /// Notes what the frame just presented did with the renderer's kept images.
    pub fn note_images_kept(&mut self, counts: KeptImageCounts) {
        if let Some(frame) = (self.section.as_mut()).and_then(|section| section.frames.last_mut()) {
            frame.kept_images = Some(counts);
        }
    }

    /// Notes that a layout pass ended which took `spent`, for the frame drawn in it, if one was.
    pub fn note_layout_pass(&mut self, spent: Duration) {
        if std::mem::take(&mut self.frame_in_layout_pass)
            && let Some(frame) = self
                .section
                .as_mut()
                .and_then(|section| section.frames.last_mut())
        {
            frame.layout_pass_ms = Some(milliseconds(spent));
        }
    }

    /// Notes what the graphics card reported since it was last asked.
    ///
    /// That is `lost` frames whose finishing it will never report, the oldest awaiting, and then the drawing time of
    /// each frame it finished, in the order they were presented.
    pub fn note_finished_frames(&mut self, finished: &[Duration], lost: u32) {
        for _ in 0..lost {
            if let Some(number) = self.awaiting_graphics_card.pop_front() {
                self.drawings.insert(number, f64::INFINITY);
            }
        }
        for drawing in finished {
            if let Some(number) = self.awaiting_graphics_card.pop_front() {
                self.drawings.insert(number, milliseconds(*drawing));
            }
        }
    }

    /// Gives each frame of `sections` the drawing time the graphics card reported for it, once it has.
    pub fn fill_drawing_times(&mut self, sections: &mut [Section]) {
        for frame in sections.iter_mut().flat_map(|section| &mut section.frames) {
            if frame.drawing_ms.is_none() {
                frame.drawing_ms = self.drawings.remove(&frame.presented_number);
            }
        }
    }
}
