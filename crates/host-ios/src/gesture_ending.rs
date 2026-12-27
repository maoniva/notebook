use objc2_ui_kit::UIGestureRecognizer;

/// Ends what `recognizer` makes of the fingers it follows, which it takes no further part in until they lift.
pub fn end_gesture(recognizer: &UIGestureRecognizer) {
    recognizer.setEnabled(false);
    recognizer.setEnabled(true);
}
