use std::cell::RefCell;
use std::fmt::Write as _;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSSet};
use objc2_quartz_core::CACurrentMediaTime;
use objc2_ui_kit::{UIEvent, UIGestureRecognizer, UIGestureRecognizerState, UITouch, UIWindow};

pub struct FingerWatchIvars {
    lines: RefCell<String>,
}

define_class!(
    #[unsafe(super(UIGestureRecognizer, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostScenarioFingerWatch"]
    #[ivars = FingerWatchIvars]
    struct FingerWatch;

    impl FingerWatch {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.record("down", touches);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.record("move", touches);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.record("up", touches);
            self.setState(UIGestureRecognizerState::Failed);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.record("cancel", touches);
            self.setState(UIGestureRecognizerState::Failed);
        }

        #[unsafe(method(canPreventGestureRecognizer:))]
        fn can_prevent(&self, _other: &UIGestureRecognizer) -> bool {
            false
        }

        #[unsafe(method(canBePreventedByGestureRecognizer:))]
        fn can_be_prevented(&self, _other: &UIGestureRecognizer) -> bool {
            false
        }
    }
);

impl FingerWatch {
    fn record(&self, phase: &str, touches: &NSSet<UITouch>) {
        let arrived_at_s = CACurrentMediaTime();
        let mut lines = self.ivars().lines.borrow_mut();
        for touch in touches {
            let place = touch.locationInView(None);
            let _ = writeln!(
                lines,
                "{phase} {:.4} {arrived_at_s:.4} {:.2} {:.2}",
                touch.timestamp(),
                place.x,
                place.y
            );
        }
    }
}

/// The fingers on a window while a scenario records it: a recognizer that sees each touch before the views under it
/// and takes none. It stops as it is dropped.
pub struct FingerRecording {
    window: Retained<UIWindow>,
    watch: Retained<FingerWatch>,
}

impl FingerRecording {
    /// Starts recording the fingers on `window`.
    pub fn on(window: Retained<UIWindow>) -> Self {
        let this =
            FingerWatch::alloc(MainThreadMarker::from(&*window)).set_ivars(FingerWatchIvars {
                lines: RefCell::new(String::new()),
            });
        // SAFETY: `init` is UIGestureRecognizer's initialiser that takes no arguments, and gives a recognizer with no
        // target, which is all a recognizer that only watches needs.
        let watch: Retained<FingerWatch> = unsafe { msg_send![super(this), init] };
        watch.setCancelsTouchesInView(false);
        watch.setDelaysTouchesBegan(false);
        watch.setDelaysTouchesEnded(false);
        window.addGestureRecognizer(&watch);
        Self { window, watch }
    }

    /// Takes what was recorded: a line for each touch that went down, moved, went up or was cancelled: which of
    /// these it did, when the finger did it and when the program was told, both on the system's clock in seconds, and
    /// its x and y in the window.
    pub fn take_lines(&self) -> String {
        self.watch.ivars().lines.take()
    }
}

impl Drop for FingerRecording {
    fn drop(&mut self) {
        self.window.removeGestureRecognizer(&self.watch);
    }
}
