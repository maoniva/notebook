use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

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
}

impl SectionKind {
    /// The kind in words, as a post names it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::ByHand => "by hand",
            Self::TestDraw => "test draw",
        }
    }
}

/// How long the host's two parts of a frame took on the main thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTimes {
    /// The app's part: building the frame's display list.
    pub app_part: Duration,
    /// Drawing it with Skia and presenting it, on the main thread.
    pub drawing_on_main_thread: Duration,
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
    /// graphics card finishing it, once [`fill_drawing_times`] has found it reported; infinite for a frame whose
    /// finishing the graphics card never reports.
    pub drawing_ms: Option<f64>,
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

/// What was recorded between [`begin_section`] and [`end_section`].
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

struct Recorder {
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

thread_local! {
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

fn with_recorder<R>(call: impl FnOnce(&mut Recorder) -> R) -> R {
    RECORDER.with_borrow_mut(|slot| {
        call(slot.get_or_insert_with(|| Recorder {
            epoch: Instant::now(),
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
        }))
    })
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Notes when the program started, for the time to its first frame presented.
pub fn note_program_started(at: Instant) {
    with_recorder(|recorder| recorder.program_started = Some(at));
}

/// The time from the program starting to its first frame presented, in milliseconds, once both are noted.
#[must_use]
pub fn cold_open_ms() -> Option<f64> {
    with_recorder(|recorder| recorder.first_frame_ms)
}

/// Starts recording a section named `label`, of frames of `kind`, ending one that still records.
pub fn begin_section(label: &str, kind: SectionKind) {
    with_recorder(|recorder| {
        let now = milliseconds(recorder.epoch.elapsed());
        recorder.events = Duration::ZERO;
        recorder.tick = None;
        recorder.cause = NO_CAUSE;
        recorder.section = Some(Section {
            label: label.to_owned(),
            kind,
            span_ms: (now, now),
            frames: Vec::new(),
            ticks: Vec::new(),
            touches_ms: Vec::new(),
        });
    });
}

/// Ends the section that records and gives it, or `None` when none does.
#[must_use]
pub fn end_section() -> Option<Section> {
    with_recorder(|recorder| {
        let mut section = recorder.section.take()?;
        section.span_ms.1 = milliseconds(recorder.epoch.elapsed());
        Some(section)
    })
}

/// How many frames the section that records holds so far.
#[must_use]
pub fn frames_in_section() -> usize {
    with_recorder(|recorder| {
        recorder
            .section
            .as_ref()
            .map_or(0, |section| section.frames.len())
    })
}

/// Names what asks for the next frame.
pub fn note_cause(cause: &'static str) {
    with_recorder(|recorder| recorder.cause = cause);
}

/// Adds `spent` to the events of the next frame.
pub fn note_event_time(spent: Duration) {
    with_recorder(|recorder| recorder.events += spent);
}

/// Notes a refresh of the pass's display link: its time and the time of the refresh after it, in seconds.
pub fn note_tick(timestamp: f64, target_timestamp: f64) {
    with_recorder(|recorder| {
        let tick = (timestamp * 1000.0, (target_timestamp - timestamp) * 1000.0);
        recorder.tick = Some(tick);
        if let Some(section) = recorder.section.as_mut() {
            section.ticks.push(Tick {
                at_ms: tick.0,
                refresh_ms: tick.1,
                frame_wanted: false,
                frame_presented: false,
            });
        }
    });
}

fn with_last_tick(call: impl FnOnce(&mut Tick)) {
    with_recorder(|recorder| {
        if let Some(tick) = recorder
            .section
            .as_mut()
            .and_then(|section| section.ticks.last_mut())
        {
            call(tick);
        }
    });
}

/// Notes that a layout pass wants a frame, for the refresh the display link last called.
pub fn note_frame_wanted() {
    with_last_tick(|tick| tick.frame_wanted = true);
}

/// Notes that the frame a layout pass wanted is the one on screen already, so none was owed for it.
pub fn note_frame_unchanged() {
    with_last_tick(|tick| tick.frame_wanted = tick.frame_presented);
}

/// Notes a touch event the platform timed at `timestamp` seconds.
pub fn note_touch(timestamp: f64) {
    with_recorder(|recorder| {
        if let Some(section) = recorder.section.as_mut() {
            section.touches_ms.push(timestamp * 1000.0);
        }
    });
}

/// Notes a frame drawn now in `times`, which is recorded when it was `presented` and a section records.
///
/// Every frame presented waits for the graphics card's report of it, in order, whether a section records or not.
pub fn note_frame(times: FrameTimes, presented: bool) {
    with_recorder(|recorder| {
        let cause = std::mem::replace(&mut recorder.cause, NO_CAUSE);
        let events = std::mem::take(&mut recorder.events);
        let tick = recorder.tick.take();
        if !presented {
            return;
        }
        let now = Instant::now();
        if recorder.first_frame_ms.is_none()
            && let Some(started) = recorder.program_started
        {
            recorder.first_frame_ms = Some(milliseconds(now.duration_since(started)));
        }
        recorder.presented += 1;
        let presented_number = recorder.presented;
        recorder.awaiting_graphics_card.push_back(presented_number);
        let at_ms = milliseconds(now.duration_since(recorder.epoch));
        let Some(section) = recorder.section.as_mut() else {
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
            presented_number,
        });
        recorder.frame_in_layout_pass = true;
    });
}

/// Notes that a layout pass ended which took `spent`, for the frame drawn in it, if one was.
pub fn note_layout_pass(spent: Duration) {
    with_recorder(|recorder| {
        if std::mem::take(&mut recorder.frame_in_layout_pass)
            && let Some(frame) = recorder
                .section
                .as_mut()
                .and_then(|section| section.frames.last_mut())
        {
            frame.layout_pass_ms = Some(milliseconds(spent));
        }
    });
}

/// Notes what the graphics card reported since it was last asked.
///
/// That is `lost` frames whose finishing it will never report, the oldest awaiting, and then the drawing time of
/// each frame it finished, in the order they were presented.
pub fn note_finished_frames(finished: impl IntoIterator<Item = Duration>, lost: u32) {
    with_recorder(|recorder| {
        for _ in 0..lost {
            if let Some(number) = recorder.awaiting_graphics_card.pop_front() {
                recorder.drawings.insert(number, f64::INFINITY);
            }
        }
        for drawing in finished {
            if let Some(number) = recorder.awaiting_graphics_card.pop_front() {
                recorder.drawings.insert(number, milliseconds(drawing));
            }
        }
    });
}

/// Gives each frame of `sections` the drawing time the graphics card reported for it, once it has.
pub fn fill_drawing_times(sections: &mut [Section]) {
    with_recorder(|recorder| {
        for frame in sections.iter_mut().flat_map(|section| &mut section.frames) {
            if frame.drawing_ms.is_none() {
                frame.drawing_ms = recorder.drawings.remove(&frame.presented_number);
            }
        }
    });
}
