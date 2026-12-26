use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSEvent, NSScrollView, NSWindow};

use super::scroll_tracing::{
    note_frame_drawn, note_frame_finished, note_frames_lost, note_scroll_event,
    note_scroller_moved, start,
};
use crate::scroll_trace::ScrollTraceOptions;
use host_apple::FinishedFrame;
use host_macos::WindowWatcher;
use host_shared::FrameLog;

/// The window watcher that records a scroll trace of the first window that opens, as its options say.
pub struct ScrollTracer {
    options: RefCell<Option<ScrollTraceOptions>>,
    program_started: Option<Instant>,
}

impl ScrollTracer {
    /// A tracer that records the trace `options` asks for. With `program_started`, it writes a scenario's moments to
    /// the frame log counted from then.
    pub fn new(options: ScrollTraceOptions, program_started: Option<Instant>) -> Rc<Self> {
        Rc::new(Self {
            options: RefCell::new(Some(options)),
            program_started,
        })
    }
}

impl WindowWatcher for ScrollTracer {
    fn window_opened(&self, window: &NSWindow, scroll_view: &NSScrollView) {
        if let Some(options) = self.options.take() {
            start(
                window,
                scroll_view,
                options,
                self.program_started.map(FrameLog::new),
            );
        }
    }

    fn scroll_event(&self, event: &NSEvent) {
        note_scroll_event(event);
    }

    fn scroller_moved(&self) {
        note_scroller_moved();
    }

    fn frame_drawn(&self, took: Duration) {
        note_frame_drawn(took);
    }

    fn frame_finished(&self, finished: FinishedFrame) {
        note_frame_finished(finished);
    }

    fn frames_lost(&self, count: u32) {
        note_frames_lost(count);
    }
}
