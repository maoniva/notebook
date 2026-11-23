use objc2::msg_send;
use objc2_ui_kit::UIGestureRecognizer;

use super::HostScrollView;

impl HostScrollView {
    pub(super) fn lets_pan_begin_where_the_notebook_takes_it(
        &self,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let notebook_pan_held = self.text_input_view().is_some_and(|view| {
            view.toolbar_holds_notebook_pan(&self.panGestureRecognizer(), recognizer)
                || view.pan_starts_outside_notebook_region(&self.panGestureRecognizer(), recognizer)
        });
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView as
        // here, and is called with the argument UIKit passed.
        !notebook_pan_held
            && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
    }
}
