use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use host_contract::Frame;
use host_ios::{FrameCause, FrameTimes, FrameWatcher};

use super::records::{Recorder, Section, SectionKind};

/// The measuring build's frame watcher: it records what the host tells it of each frame, on the real clock, and
/// gives the host the frame of a test draw in place of the app's.
#[derive(Debug)]
pub struct FrameRecords {
    recorder: RefCell<Recorder>,
    in_place_of_app: RefCell<Option<Frame>>,
    frames_not_presented: Cell<u32>,
}

/// What a frame's cause is called in a post.
#[must_use]
pub const fn cause_words(cause: FrameCause) -> &'static str {
    match cause {
        FrameCause::Touch => "touch",
        FrameCause::Scroll => "scroll",
        FrameCause::HeldFrame => "frame held from the commit before",
        FrameCause::ThreadWake => "woken by a thread",
        FrameCause::InPlaceOfApp => "test draw",
    }
}

impl FrameRecords {
    /// Records counted from now, for a program that started at `program_started`.
    #[must_use]
    pub fn new(program_started: Instant) -> Self {
        let mut recorder = Recorder::new(Instant::now());
        recorder.note_program_started(program_started);
        Self {
            recorder: RefCell::new(recorder),
            in_place_of_app: RefCell::new(None),
            frames_not_presented: Cell::new(0),
        }
    }

    /// Calls `call` with the recorder.
    pub fn with_recorder<R>(&self, call: impl FnOnce(&mut Recorder) -> R) -> R {
        call(&mut self.recorder.borrow_mut())
    }

    /// Starts recording a section named `label`, of frames of `kind`, now.
    pub fn begin_section(&self, label: &str, kind: SectionKind) {
        self.with_recorder(|recorder| recorder.begin_section(label, kind, Instant::now()));
    }

    /// Ends the section that records now and gives it, or `None` when none does.
    #[must_use]
    pub fn end_section(&self) -> Option<Section> {
        self.with_recorder(|recorder| recorder.end_section(Instant::now()))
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
        self.with_recorder(|recorder| recorder.note_frame(times, presented, Instant::now()));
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
