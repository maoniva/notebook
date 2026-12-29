use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_ui_kit::{UIGestureRecognizer, UIGestureRecognizerState, UITouch, UIView};

use super::TextInputView;
use super::tap_watch::TapWatch;
use crate::gesture_ending::end_gesture;

impl TextInputView {
    pub(super) fn is_text_gesture(&self, recognizer: &UIGestureRecognizer) -> bool {
        let view: &UIView = self.as_ref();
        recognizer
            .view()
            .is_some_and(|recognizer_view| std::ptr::eq(&raw const *recognizer_view, view))
    }

    pub(super) fn end_text_gestures_of(&self, touch: &UITouch) {
        for recognizer in self.text_gestures_of(touch) {
            end_gesture(&recognizer);
        }
    }

    pub(super) fn end_waiting_text_gestures_of(&self, touch: &UITouch) {
        for recognizer in self.text_gestures_of(touch) {
            let other_finger_on_it = recognizer.numberOfTouches() > 1;
            if recognizer.state() == UIGestureRecognizerState::Possible && !other_finger_on_it {
                end_gesture(&recognizer);
            }
        }
    }

    fn text_gestures_of(&self, touch: &UITouch) -> Vec<Retained<UIGestureRecognizer>> {
        let recognizers = touch.gestureRecognizers();
        (recognizers.iter().flat_map(|all| all.iter()))
            .filter(|recognizer| {
                let object: &AnyObject = recognizer.as_ref();
                let is_tap_watch = object.downcast_ref::<TapWatch>().is_some();
                self.is_text_gesture(recognizer) && !is_tap_watch && recognizer.isEnabled()
            })
            .collect()
    }
}
