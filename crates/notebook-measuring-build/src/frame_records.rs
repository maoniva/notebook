use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use drawing::KeptImageCounts;
use host_contract::Frame;
use host_ios::{FrameCause, FrameTimes, FrameWatcher};

use super::records::{Recorder, Section, SectionKind};
use super::summary::{COLD_OPEN_NUMBER, json_of_post, text_of_summaries};

/// Which sections a post holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostScope {
    /// The sections kept since the last post of this scope.
    SinceLastPost,
    /// Every section kept since the pass began.
    Whole,
}

/// What a post says besides its sections.
#[derive(Clone, Copy, Debug)]
pub struct PostFacts<'a> {
    /// Each a name with its value already as JSON, such as the device and the pass.
    pub facts: &'a [(&'a str, String)],
    /// Each a name with a number, such as a footprint; the time from the program starting to its first frame
    /// presented is added once the records hold it.
    pub numbers: &'a [(String, f64)],
    /// The refresh that stands in for a section whose refreshes no display link measured, in milliseconds.
    pub shortest_refresh_ms: f64,
}

/// The measuring build's frame watcher, and the posts of what it recorded.
///
/// It records what the host tells it of each frame against the clock it is given, keeps the sections of a pass,
/// builds the posts of them, and gives the host the frame of a test draw in place of the app's.
pub struct FrameRecords {
    clock: Box<dyn Fn() -> Instant>,
    recorder: RefCell<Recorder>,
    sections: RefCell<Vec<Section>>,
    sections_posted: Cell<usize>,
    in_place_of_app: RefCell<Option<Frame>>,
    frames_not_presented: Cell<u32>,
}

const fn cause_words(cause: FrameCause) -> &'static str {
    match cause {
        FrameCause::Touch => "touch",
        FrameCause::Scroll => "scroll",
        FrameCause::HeldFrame => "frame held from the commit before",
        FrameCause::ThreadWake => "woken by a thread",
        FrameCause::InPlaceOfApp => "test draw",
    }
}

impl std::fmt::Debug for FrameRecords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameRecords")
            .field("recorder", &self.recorder)
            .field("sections", &self.sections)
            .finish_non_exhaustive()
    }
}

impl FrameRecords {
    /// Records whose times count from what `clock` gives now, for a program that started at `program_started`.
    #[must_use]
    pub fn new(program_started: Instant, clock: Box<dyn Fn() -> Instant>) -> Self {
        let mut recorder = Recorder::new(clock());
        recorder.note_program_started(program_started);
        Self {
            clock,
            recorder: RefCell::new(recorder),
            sections: RefCell::new(Vec::new()),
            sections_posted: Cell::new(0),
            in_place_of_app: RefCell::new(None),
            frames_not_presented: Cell::new(0),
        }
    }

    fn with_recorder<R>(&self, call: impl FnOnce(&mut Recorder) -> R) -> R {
        call(&mut self.recorder.borrow_mut())
    }

    /// Forgets the sections kept, for a new pass.
    pub fn forget_sections(&self) {
        self.sections.borrow_mut().clear();
        self.sections_posted.set(0);
    }

    /// Starts recording a section named `label`, of frames of `kind`, now.
    pub fn begin_section(&self, label: &str, kind: SectionKind) {
        let now = (self.clock)();
        self.with_recorder(|recorder| recorder.begin_section(label, kind, now));
    }

    /// Ends the section that records now and keeps it for the posts, if one records.
    pub fn keep_section(&self) {
        let now = (self.clock)();
        if let Some(section) = self.with_recorder(|recorder| recorder.end_section(now)) {
            self.sections.borrow_mut().push(section);
        }
    }

    /// How many sections are kept.
    #[must_use]
    pub fn sections_kept(&self) -> usize {
        self.sections.borrow().len()
    }

    /// How many frames the section that records holds so far.
    #[must_use]
    pub fn frames_in_section(&self) -> usize {
        self.with_recorder(|recorder| recorder.frames_in_section())
    }

    /// Notes a refresh of the pass's display link: its time and the time of the refresh after it, in seconds.
    pub fn note_tick(&self, timestamp: f64, target_timestamp: f64) {
        self.with_recorder(|recorder| recorder.note_tick(timestamp, target_timestamp));
    }

    /// Names what asks for the next frame.
    pub fn note_cause(&self, cause: &'static str) {
        self.with_recorder(|recorder| recorder.note_cause(cause));
    }

    /// Has the host draw `frame` in place of the app's at its next layout pass.
    pub fn draw_in_place_of_app(&self, frame: Frame) {
        self.in_place_of_app.replace(Some(frame));
    }

    /// How many frames the host drew and did not present since this was last asked.
    pub const fn take_frames_not_presented(&self) -> u32 {
        self.frames_not_presented.replace(0)
    }

    /// The JSON document of a post of the sections `scope` names, with each frame's drawing time the graphics card
    /// has reported so far.
    #[must_use]
    pub fn post(&self, scope: PostScope, said: PostFacts<'_>) -> String {
        let mut sections = self.sections.borrow_mut();
        self.with_recorder(|recorder| recorder.fill_drawing_times(&mut sections));
        let first = match scope {
            PostScope::SinceLastPost => self.sections_posted.replace(sections.len()),
            PostScope::Whole => 0,
        };
        let cold_open = self
            .with_recorder(|recorder| recorder.cold_open_ms())
            .map(|cold_open| (COLD_OPEN_NUMBER.to_owned(), cold_open));
        let numbers: Vec<(String, f64)> = said.numbers.iter().cloned().chain(cold_open).collect();
        json_of_post(
            said.facts,
            &numbers,
            sections.get(first..).unwrap_or_default(),
            said.shortest_refresh_ms,
        )
    }

    /// A few lines for each of `numbers` and each section kept, for the measuring screen.
    #[must_use]
    pub fn summaries(&self, numbers: &[(String, f64)], shortest_refresh_ms: f64) -> String {
        text_of_summaries(numbers, &self.sections.borrow(), shortest_refresh_ms)
    }
}

impl FrameWatcher for FrameRecords {
    fn frame_asked(&self, cause: FrameCause) {
        self.note_cause(cause_words(cause));
    }

    fn events_passed(&self, took: Duration) {
        self.with_recorder(|recorder| recorder.note_event_time(took));
    }

    fn touch_arrived(&self, timestamp: f64) {
        self.with_recorder(|recorder| recorder.note_touch(timestamp));
    }

    fn frame_wanted(&self) {
        self.with_recorder(Recorder::note_frame_wanted);
    }

    fn frame_unchanged(&self) {
        self.with_recorder(Recorder::note_frame_unchanged);
    }

    fn frame_drawn(&self, times: FrameTimes, presented: bool) {
        if !presented {
            self.frames_not_presented
                .set(self.frames_not_presented.get() + 1);
        }
        let now = (self.clock)();
        self.with_recorder(|recorder| recorder.note_frame(times, presented, now));
    }

    fn images_kept(&self, counts: KeptImageCounts) {
        self.with_recorder(|recorder| recorder.note_images_kept(counts));
    }

    fn frames_finished(&self, drawing_times: &[Duration], lost: u32) {
        self.with_recorder(|recorder| recorder.note_finished_frames(drawing_times, lost));
    }

    fn layout_pass_ended(&self, took: Duration) {
        self.with_recorder(|recorder| recorder.note_layout_pass(took));
    }

    fn frame_in_place_of_app(&self) -> Option<Frame> {
        self.in_place_of_app.take()
    }
}
