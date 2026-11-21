use objc2::msg_send;
use objc2_ui_kit::UIGestureRecognizer;

use super::HostScrollView;

impl HostScrollView {
    pub(super) fn lets_pan_begin_off_the_toolbar(&self, recognizer: &UIGestureRecognizer) -> bool {
        let toolbar_holds_notebook = self.text_input_view().is_some_and(|view| {
            view.toolbar_holds_notebook_pan(&self.panGestureRecognizer(), recognizer)
        });
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView as
        // here, and is called with the argument UIKit passed.
        !toolbar_holds_notebook
            && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
    }
}
