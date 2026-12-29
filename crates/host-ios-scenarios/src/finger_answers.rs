use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::time::Duration;

use host_contract::Frame;
use host_ios::{FrameCause, FrameTimes, FrameWatcher, watch_frames};
use objc2_quartz_core::CACurrentMediaTime;

thread_local! {
    static LINES: RefCell<Option<String>> = const { RefCell::new(None) };
}

struct AnswerWatch;

/// Starts noting how the app answers the fingers, afresh.
pub fn start_noting_answers() {
    LINES.set(Some(String::new()));
    watch_frames(Rc::new(AnswerWatch));
}

/// Takes what was noted: a line for each touch event the host passed on, `told`, with when the finger did it and when
/// the host was told, one for each frame presented, `drawn`, and one for each menu of the platform's opened, `menu`,
/// each with when it was, on the system's clock in seconds.
pub fn take_answers() -> String {
    LINES.take().unwrap_or_default()
}

fn note(line: std::fmt::Arguments<'_>) {
    LINES.with_borrow_mut(|lines| {
        if let Some(lines) = lines {
            let _ = writeln!(lines, "{line}");
        }
    });
}

impl FrameWatcher for AnswerWatch {
    fn frame_asked(&self, _cause: FrameCause) {}

    fn events_passed(&self, _took: Duration) {}

    fn touch_arrived(&self, timestamp: f64) {
        note(format_args!(
            "told {timestamp:.4} {:.4}",
            CACurrentMediaTime()
        ));
    }

    fn frame_wanted(&self) {}

    fn frame_unchanged(&self) {}

    fn frame_drawn(&self, _times: FrameTimes, presented: bool) {
        if presented {
            note(format_args!("drawn {:.4}", CACurrentMediaTime()));
        }
    }

    fn platform_menu_opens(&self) {
        note(format_args!("menu {:.4}", CACurrentMediaTime()));
    }

    fn frames_finished(&self, _drawing_times: &[Duration], _lost: u32) {}

    fn layout_pass_ended(&self, _took: Duration) {}

    fn frame_in_place_of_app(&self) -> Option<Frame> {
        None
    }
}
