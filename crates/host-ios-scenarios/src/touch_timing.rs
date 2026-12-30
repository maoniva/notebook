use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use host_contract::{Frame, PointerPhase};
use host_ios::{FrameCause, FrameTimes, FrameWatcher, stop_watching_frames, watch_frames};
use objc2_quartz_core::CACurrentMediaTime;
use objc2_ui_kit::UIView;

use super::finger_recording::FingerRecording;

struct TouchTiming {
    fingers: FingerRecording,
    lines: String,
}

thread_local! {
    static TOUCH_TIMING: RefCell<Option<TouchTiming>> = const { RefCell::new(None) };
}

struct TouchTimingWatch;

/// Starts timing the fingers on the window of `view`, what the app is told of them, its frames and the platform's
/// menus.
pub fn start_touch_timing(view: &UIView) {
    let Some(window) = view.window() else {
        return;
    };
    TOUCH_TIMING.set(Some(TouchTiming {
        fingers: FingerRecording::on(window),
        lines: String::new(),
    }));
    watch_frames(Rc::new(TouchTimingWatch));
}

/// Ends the timing and writes it to `folder`: to `scrolled-touch-timing-fingers.txt` what
/// [`FingerRecording::take_lines`] gives, and to `scrolled-touch-timing.txt` a line for each touch event that reached
/// the host, `told-` and the phase iOS gave it, one for each frame presented, `drawn`, one for each menu the host
/// turned to open that then showed, `menu-turned-to`, and one for its showing, `menu-shown`, each with when it was, on
/// the system's clock in seconds. Both lines of a menu are written as it shows, so `menu-turned-to` may come after
/// lines of later moments. The names start with `scrolled-` for `drive.sh`, which copies such files out of the
/// simulator.
pub fn end_touch_timing(folder: &Path) {
    stop_watching_frames();
    if let Some(timing) = TOUCH_TIMING.take() {
        let _ = std::fs::write(folder.join("scrolled-touch-timing.txt"), timing.lines);
        let fingers = timing.fingers.take_lines();
        let _ = std::fs::write(folder.join("scrolled-touch-timing-fingers.txt"), fingers);
    }
}

fn note_moment(what: &str, at_s: f64) {
    TOUCH_TIMING.with_borrow_mut(|timing| {
        if let Some(timing) = timing {
            let _ = writeln!(timing.lines, "{what} {at_s:.4}");
        }
    });
}

const fn told_line_kind(phase: PointerPhase) -> &'static str {
    match phase {
        PointerPhase::Down => "told-down",
        PointerPhase::Up => "told-up",
        PointerPhase::Cancel => "told-cancel",
        PointerPhase::Move | PointerPhase::Enter | PointerPhase::Leave => "told-move",
    }
}

impl FrameWatcher for TouchTimingWatch {
    fn frame_asked(&self, _cause: FrameCause) {}

    fn events_passed(&self, _took: Duration) {}

    fn touch_arrived(&self, _timestamp: f64, phase: PointerPhase) {
        note_moment(told_line_kind(phase), CACurrentMediaTime());
    }

    fn frame_wanted(&self) {}

    fn frame_unchanged(&self) {}

    fn frame_drawn(&self, _times: FrameTimes, presented: bool) {
        if presented {
            note_moment("drawn", CACurrentMediaTime());
        }
    }

    fn platform_menu_shown(&self, took: Duration) {
        let shown_at_s = CACurrentMediaTime();
        note_moment("menu-turned-to", shown_at_s - took.as_secs_f64());
        note_moment("menu-shown", shown_at_s);
    }

    fn frames_finished(&self, _drawing_times: &[Duration], _lost: u32) {}

    fn layout_pass_ended(&self, _took: Duration) {}

    fn frame_in_place_of_app(&self) -> Option<Frame> {
        None
    }
}
