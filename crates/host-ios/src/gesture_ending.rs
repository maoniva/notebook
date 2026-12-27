use objc2_ui_kit::UIGestureRecognizer;

/// Ends the gesture `recognizer` is following. It ignores the fingers now down until they lift.
pub fn end_gesture(recognizer: &UIGestureRecognizer) {
    recognizer.setEnabled(false);
    recognizer.setEnabled(true);
}
