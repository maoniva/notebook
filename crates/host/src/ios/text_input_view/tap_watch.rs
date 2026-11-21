use std::cell::Cell;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{UIEvent, UIGestureRecognizer, UIGestureRecognizerState, UITouch, UIView};

use super::TextInputView;

const TAP_LONGEST_PRESS: Duration = Duration::from_millis(350);
const TAP_LATEST_ASK: Duration = Duration::from_millis(500);

/// When the last touch on the text input view began and was last seen, whether it is still down, where it is in the
/// window, and when the platform last changed the selection.
#[derive(Default)]
pub struct TapTimes {
    touching: Cell<bool>,
    finger_in_window: Cell<Option<CGPoint>>,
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
        fn touches_began(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            let now = Instant::now();
            self.ivars().touching.set(true);
            self.ivars().began.set(Some(now));
            self.ivars().last_seen.set(Some(now));
            self.see_finger(touches);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().last_seen.set(Some(Instant::now()));
            self.see_finger(touches);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().last_seen.set(Some(Instant::now()));
            self.lift_finger();
            self.setState(UIGestureRecognizerState::Failed);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.lift_finger();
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

    /// Where the finger is in the window while one finger drags a selection the platform changed since it touched
    /// down, as when it drags a selection handle.
    pub fn finger_dragging_selection(&self) -> Option<CGPoint> {
        let times = self.ivars();
        let changed_since_down = match (times.began.get(), times.selection_changed.get()) {
            (Some(began), Some(changed)) => changed >= began,
            _ => false,
        };
        times
            .finger_in_window
            .get()
            .filter(|_| times.touching.get() && changed_since_down)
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

impl TapWatch {
    fn see_finger(&self, touches: &NSSet<UITouch>) {
        let place = (touches.count() == 1)
            .then(|| touches.anyObject())
            .flatten()
            .map(|touch| touch.locationInView(None));
        self.ivars().finger_in_window.set(place);
        self.tell_text_input_view();
    }

    fn lift_finger(&self) {
        self.ivars().touching.set(false);
        self.ivars().finger_in_window.set(None);
        self.tell_text_input_view();
    }

    fn tell_text_input_view(&self) {
        let view: Option<Retained<UIView>> = self.view();
        if let Some(view) = view.as_deref().and_then(|view| {
            let object: &objc2::runtime::AnyObject = view.as_ref();
            object.downcast_ref::<TextInputView>()
        }) {
            view.follow_handle_drag();
        }
    }
}
