use std::cell::Cell;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{UIEvent, UIGestureRecognizer, UIGestureRecognizerState, UITouch};

const TAP_LONGEST_PRESS: Duration = Duration::from_millis(350);
const TAP_LATEST_ASK: Duration = Duration::from_millis(500);

/// When the last touch on the text input view began and was last seen, whether it is still down, and when the
/// platform last changed the selection.
#[derive(Default)]
pub struct TapTimes {
    touching: Cell<bool>,
    began: Cell<Option<Instant>>,
    last_seen: Cell<Option<Instant>>,
    selection_changed: Cell<Option<Instant>>,
}

define_class!(
    #[unsafe(super(UIGestureRecognizer, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTapWatch"]
    #[ivars = TapTimes]
    pub struct TapWatch;

    impl TapWatch {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            let now = Instant::now();
            self.ivars().touching.set(true);
            self.ivars().began.set(Some(now));
            self.ivars().last_seen.set(Some(now));
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().last_seen.set(Some(Instant::now()));
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().last_seen.set(Some(Instant::now()));
            self.ivars().touching.set(false);
            self.setState(UIGestureRecognizerState::Failed);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().touching.set(false);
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

impl TapWatch {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TapTimes::default());
        // SAFETY: `init` is UIGestureRecognizer's initialiser that takes no arguments, and gives a recognizer with no
        // target, which is all a recognizer that only watches needs.
        let watch: Retained<Self> = unsafe { msg_send![super(this), init] };
        watch.setCancelsTouchesInView(false);
        watch.setDelaysTouchesBegan(false);
        watch.setDelaysTouchesEnded(false);
        watch
    }

    /// Notes that the platform changed the selection now.
    pub fn note_selection_changed(&self) {
        self.ivars().selection_changed.set(Some(Instant::now()));
    }

    /// Whether the last touch was a tap that ended a moment ago and left the selection as it was.
    pub fn after_tap_in_place(&self) -> bool {
        let times = self.ivars();
        let (Some(began), Some(last_seen)) = (times.began.get(), times.last_seen.get()) else {
            return false;
        };
        !times.touching.get()
            && last_seen.elapsed() < TAP_LATEST_ASK
            && last_seen.duration_since(began) < TAP_LONGEST_PRESS
            && times
                .selection_changed
                .get()
                .is_none_or(|changed| changed < began)
    }
}
