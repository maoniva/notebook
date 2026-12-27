use host_contract::ScrollAxis;
use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_ui_kit::{UIGestureRecognizer, UIPanGestureRecognizer, UIView};

use super::HostScrollView;

const TRAVEL_TOO_SHORT_TO_TELL: f64 = 1.0;

impl HostScrollView {
    pub(super) fn lets_pan_begin_where_the_notebook_takes_it(
        &self,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let own_pan: &UIGestureRecognizer = &self.panGestureRecognizer();
        let view: &UIView = self.as_ref();
        let across = std::ptr::eq(own_pan, recognizer)
            && pan_is_across(recognizer, view, ScrollAxis::Vertical);
        let notebook_pan_held = self.text_input_view().is_some_and(|view| {
            view.toolbar_holds_notebook_pan(&self.panGestureRecognizer(), recognizer)
                || view.app_keeps_pan(&self.panGestureRecognizer(), recognizer)
                || view.pan_starts_outside_notebook_region(&self.panGestureRecognizer(), recognizer)
        });
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView as
        // here, and is called with the argument UIKit passed.
        let above: bool = unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] };
        if let Some(text) = self.text_input_view() {
            let pan = self.panGestureRecognizer();
            crate::sheet_prototype::note(&format!(
                "own={} across={across} toolbar={} keeps={} outside={} superclass={above} offset={:.1}",
                std::ptr::eq(own_pan, recognizer),
                text.toolbar_holds_notebook_pan(&pan, recognizer),
                text.app_keeps_pan(&pan, recognizer),
                text.pan_starts_outside_notebook_region(&pan, recognizer),
                self.contentOffset().y
            ));
        }
        !across && !notebook_pan_held && above
    }
}

/// Whether `recognizer` is a pan whose finger has travelled further across `axis` than along it, in `view`, or moves
/// so while it has not yet travelled far enough to tell.
pub fn pan_is_across(recognizer: &UIGestureRecognizer, view: &UIView, axis: ScrollAxis) -> bool {
    let object: &AnyObject = recognizer.as_ref();
    let Some(pan) = object.downcast_ref::<UIPanGestureRecognizer>() else {
        return false;
    };
    let travel = pan.translationInView(Some(view));
    let travel = if travel.x.abs() + travel.y.abs() < TRAVEL_TOO_SHORT_TO_TELL {
        pan.velocityInView(Some(view))
    } else {
        travel
    };
    let (along, across) = match axis {
        ScrollAxis::Vertical => (travel.y, travel.x),
        ScrollAxis::Horizontal => (travel.x, travel.y),
    };
    across.abs() > along.abs()
}
