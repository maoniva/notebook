use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSObject, NSSet};
use objc2_quartz_core::CACurrentMediaTime;
use objc2_ui_kit::{UIEvent, UIGestureRecognizer, UIGestureRecognizerState, UITouch, UIView};

use super::TextInputView;
use crate::caret_tap::{CaretTap, FingerPoint};

const TAP_LONGEST_PRESS: Duration = Duration::from_millis(350);
const TAP_LATEST_ASK: Duration = Duration::from_millis(500);

/// Where a finger is in the window, and where it touched down.
#[derive(Clone, Copy, Debug)]
pub struct FingerPlaces {
    pub now: CGPoint,
    pub down: CGPoint,
}

/// When the last touch on the text input view began and was last seen, whether it is still down, where it is in the
/// window, when the platform last changed the selection, whether the touch taps the caret in place, and when the last
/// tap on the caret ended.
#[derive(Default)]
pub struct TapTimes {
    touching: Cell<bool>,
    finger_in_window: Cell<Option<CGPoint>>,
    down_in_window: Cell<Option<CGPoint>>,
    text_gesture_began: Cell<bool>,
    began: Cell<Option<Instant>>,
    last_seen: Cell<Option<Instant>>,
    selection_changed: Cell<Option<Instant>>,
    caret_tap: RefCell<CaretTap>,
    caret_tapped: Cell<Option<Instant>>,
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
            self.ivars().text_gesture_began.set(false);
            self.ivars().caret_tapped.set(None);
            self.start_caret_tap(touches);
            self.see_finger(touches);
            self.ivars().down_in_window.set(self.ivars().finger_in_window.get());
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars().last_seen.set(Some(Instant::now()));
            self.see_finger(touches);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            let now = Instant::now();
            self.ivars().last_seen.set(Some(now));
            let tapped_caret = self
                .ivars()
                .caret_tap
                .borrow_mut()
                .finger_lifted(CACurrentMediaTime());
            if tapped_caret {
                self.ivars().caret_tapped.set(Some(now));
            }
            self.lift_finger();
            self.setState(UIGestureRecognizerState::Failed);
            if tapped_caret && let Some(view) = self.text_input_view() {
                view.tell_caret_tapped();
            }
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, _touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.ivars()
                .caret_tap
                .borrow_mut()
                .finger_cancelled(CACurrentMediaTime());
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

    /// Where one finger is in the window, and where it touched down, once it drives a gesture of the platform's
    /// over the text, such as the drag of a selection handle or of the loupe, until it lifts.
    pub fn finger_in_text_gesture(&self) -> Option<FingerPlaces> {
        let times = self.ivars();
        if !times.touching.get()
            || !times.text_gesture_began.get()
            || times.caret_tap.borrow().holds()
        {
            return None;
        }
        Some(FingerPlaces {
            now: times.finger_in_window.get()?,
            down: times.down_in_window.get()?,
        })
    }

    /// Where the last finger on the text input view touched down in the window, also once it has lifted, since UIKit
    /// asks whether its tap may begin before or after this recognizer is told of the lift. `None` before the first, and
    /// after two at once.
    pub fn last_finger_down_in_window(&self) -> Option<CGPoint> {
        self.ivars().down_in_window.get()
    }

    /// Whether a finger is tapping the caret in place, or tapped it a moment ago, so that the selection UIKit sets
    /// for the touch is not taken: UIKit drags the caret once the finger moves a point, and places it anew after a
    /// tap beside it.
    pub fn keeps_caret(&self) -> bool {
        self.ivars().caret_tap.borrow().holds() || self.after_caret_tap()
    }

    /// Whether a finger tapped the caret in place a moment ago, for which the host asked the app for the toolbar
    /// itself.
    pub fn after_caret_tap(&self) -> bool {
        self.ivars()
            .caret_tapped
            .get()
            .is_some_and(|tapped| tapped.elapsed() < TAP_LATEST_ASK)
    }

    /// Whether the last touch was a tap that ended a moment ago and left the selection as it was.
    pub fn after_tap_in_place(&self) -> bool {
        self.after_tap()
            .is_some_and(|moved_selection| !moved_selection)
    }

    /// Whether the last touch was a tap that ended a moment ago and moved the selection.
    pub fn after_tap_that_moved_selection(&self) -> bool {
        self.after_tap().unwrap_or(false)
    }

    fn after_tap(&self) -> Option<bool> {
        let times = self.ivars();
        let (began, last_seen) = (times.began.get()?, times.last_seen.get()?);
        let tapped = !times.touching.get()
            && last_seen.elapsed() < TAP_LATEST_ASK
            && last_seen.duration_since(began) < TAP_LONGEST_PRESS;
        tapped.then(|| {
            times
                .selection_changed
                .get()
                .is_some_and(|changed| changed >= began)
        })
    }
}

impl TapWatch {
    fn start_caret_tap(&self, touches: &NSSet<UITouch>) {
        let place = (touches.count() == 1)
            .then(|| touches.anyObject())
            .flatten()
            .map(|touch| touch.locationInView(None));
        let caret = place.and_then(|place| {
            self.text_input_view()
                .and_then(|view| view.caret_for_tap_at(place))
        });
        let place = place.unwrap_or(CGPoint::new(0.0, 0.0));
        self.ivars().caret_tap.borrow_mut().finger_down(
            FingerPoint {
                x: place.x,
                y: place.y,
            },
            caret,
            CACurrentMediaTime(),
        );
    }

    /// Notes where the finger of `touches` is and whether it drives a gesture of the platform's over the text by now,
    /// and tells the text input view. A gesture on a view around the text is none, such as a scroll view's pan or one
    /// of `UIKit`'s sheet over the app.
    pub fn see_finger(&self, touches: &NSSet<UITouch>) {
        let touch = (touches.count() == 1)
            .then(|| touches.anyObject())
            .flatten();
        let place = touch.as_ref().map(|touch| touch.locationInView(None));
        self.ivars().finger_in_window.set(place);
        if let Some(place) = place {
            self.ivars().caret_tap.borrow_mut().finger_at(FingerPoint {
                x: place.x,
                y: place.y,
            });
        }
        let gestures = touch.and_then(|touch| touch.gestureRecognizers());
        let text_input_view = self.view();
        let text_gesture_began =
            gestures
                .iter()
                .flat_map(|gestures| gestures.iter())
                .any(|gesture| {
                    let state = gesture.state();
                    let moving = state == UIGestureRecognizerState::Began
                        || state == UIGestureRecognizerState::Changed;
                    let over_the_text = gesture
                        .view()
                        .zip(text_input_view.as_ref())
                        .is_some_and(|(view, text)| view.isDescendantOfView(text));
                    let object: &AnyObject = gesture.as_ref();
                    moving && over_the_text && !std::ptr::eq(object, self.as_ref())
                });
        if text_gesture_began {
            self.ivars().text_gesture_began.set(true);
        }
        self.tell_text_input_view();
    }

    fn lift_finger(&self) {
        self.ivars().touching.set(false);
        self.ivars().finger_in_window.set(None);
        self.ivars().text_gesture_began.set(false);
        self.tell_text_input_view();
    }

    fn tell_text_input_view(&self) {
        if let Some(view) = self.text_input_view() {
            view.follow_handle_drag();
        }
    }

    fn text_input_view(&self) -> Option<Retained<TextInputView>> {
        let view: Retained<UIView> = self.view()?;
        let object: &AnyObject = view.as_ref();
        object.downcast_ref::<TextInputView>().map(Message::retain)
    }
}
