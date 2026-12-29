use std::cell::RefCell;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_foundation::{NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::UIScrollView;

use super::finger_answers::{start_noting_answers, take_answers};
use super::finger_recording::FingerRecording;

/// Where a recording goes: the scroll view's offsets, and the fingers on its window.
pub struct RecordingFiles {
    /// A line for each refresh of the screen.
    pub offsets: PathBuf,
    /// A line for each touch.
    pub fingers: PathBuf,
    /// A line for each touch the app was told of, each frame and each menu.
    pub answers: PathBuf,
}

impl RecordingFiles {
    /// The files `scrolled-recording.txt`, `scrolled-fingers.txt` and `scrolled-answers.txt` in `folder`.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            offsets: folder.join("scrolled-recording.txt"),
            fingers: folder.join("scrolled-fingers.txt"),
            answers: folder.join("scrolled-answers.txt"),
        }
    }
}

struct Recording {
    scroll_view: Weak<UIScrollView>,
    until_s: f64,
    lines: String,
    files: RecordingFiles,
    fingers: Option<FingerRecording>,
    text_reading: Box<dyn Fn() -> String>,
    display_link: Retained<CADisplayLink>,
}

thread_local! {
    static RECORDING: RefCell<Option<Recording>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostScenarioRecordingTarget"]
    struct RecordingTarget;

    unsafe impl NSObjectProtocol for RecordingTarget {}

    impl RecordingTarget {
        #[unsafe(method(refresh:))]
        fn refresh(&self, display_link: &CADisplayLink) {
            refreshed(display_link.timestamp());
        }
    }
);

/// Records where `scroll_view` is scrolled to at each refresh of the screen for `seconds`, then writes a line for
/// each refresh, its time on the system's clock in seconds, the offset and what `text_reading` gives then, and one for
/// each touch on its window, to `files`, and how the app answered the touches.
pub fn record_scrolling(
    scroll_view: &UIScrollView,
    seconds: f64,
    files: RecordingFiles,
    text_reading: Box<dyn Fn() -> String>,
) {
    let mtm = MainThreadMarker::from(scroll_view);
    start_noting_answers();
    let target = RecordingTarget::alloc(mtm).set_ivars(());
    // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
    let target: Retained<RecordingTarget> = unsafe { msg_send![super(target), init] };
    let target_object: &AnyObject = &target;
    // SAFETY: the target is an object of the class defined above, whose `refresh:` takes the display link and returns
    // nothing, as a display link's selector must. The display link retains its target.
    let display_link =
        unsafe { CADisplayLink::displayLinkWithTarget_selector(target_object, sel!(refresh:)) };
    // SAFETY: `NSRunLoopCommonModes` is a constant Foundation defines and never frees, and the main run loop is this,
    // the main, thread's.
    unsafe { display_link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
    let recording = Recording {
        scroll_view: Weak::new(scroll_view),
        until_s: objc2_quartz_core::CACurrentMediaTime() + seconds,
        lines: String::new(),
        files,
        fingers: scroll_view.window().map(FingerRecording::on),
        text_reading,
        display_link,
    };
    if let Some(earlier) = RECORDING.with_borrow_mut(|slot| slot.replace(recording)) {
        earlier.display_link.invalidate();
    }
}

fn refreshed(at_s: f64) {
    let finished = RECORDING.with_borrow_mut(|slot| {
        let recording = slot.as_mut()?;
        if let Some(scroll_view) = recording.scroll_view.load() {
            let _ = writeln!(
                recording.lines,
                "{at_s:.4} {:.3} {}",
                scroll_view.contentOffset().y,
                (recording.text_reading)()
            );
        }
        (at_s >= recording.until_s).then(|| slot.take()).flatten()
    });
    if let Some(recording) = finished {
        recording.display_link.invalidate();
        let _ = std::fs::write(&recording.files.offsets, recording.lines);
        let _ = std::fs::write(&recording.files.answers, take_answers());
        if let Some(fingers) = recording.fingers {
            let _ = std::fs::write(&recording.files.fingers, fingers.take_lines());
        }
    }
}
