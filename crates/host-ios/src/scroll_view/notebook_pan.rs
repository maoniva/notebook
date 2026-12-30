use host_contract::ScrollAxis;
use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_ui_kit::{UIGestureRecognizer, UIPanGestureRecognizer, UIScrollView, UIView, UIWindow};

use super::HostScrollView;
use crate::gesture_ending::end_gesture;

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
                || view.selection_keeps_notebook_pan(&self.panGestureRecognizer(), recognizer)
                || view.app_keeps_pan(&self.panGestureRecognizer(), recognizer)
                || view.pan_starts_where_notebook_does_not_scroll(
                    &self.panGestureRecognizer(),
                    recognizer,
                )
        });
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView as
        // here, and is called with the argument UIKit passed.
        !across
            && !notebook_pan_held
            && !is_pan_of_the_window(recognizer)
            && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
    }

    /// Takes the finger from the scroll view's pan if it has it, and leaves the scroll view where it is.
    pub fn let_go_of_finger(&self) {
        if self.isDragging() {
            end_gesture(&self.panGestureRecognizer());
        }
    }
}

/// Whether `recognizer` is a pan of the window's own, such as the one with which `UIKit` drags a sheet away once a
/// finger that went down beside it reaches it. None begins over the app area, whose scrollers go on with the finger
/// instead.
pub fn is_pan_of_the_window(recognizer: &UIGestureRecognizer) -> bool {
    let object: &AnyObject = recognizer.as_ref();
    object.downcast_ref::<UIPanGestureRecognizer>().is_some()
        && recognizer
            .view()
            .is_some_and(|view| view.downcast_ref::<UIWindow>().is_some())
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

/// Whether `recognizer` is the pan with which a scroll view scrolls, whichever view has it.
pub fn is_pan_of_a_scroll_view(recognizer: &UIGestureRecognizer) -> bool {
    recognizer.delegate().is_some_and(|delegate| {
        let delegate: &AnyObject = (*delegate).as_ref();
        delegate
            .downcast_ref::<UIScrollView>()
            .is_some_and(|scroll_view| {
                let pan: &UIGestureRecognizer = &scroll_view.panGestureRecognizer();
                std::ptr::eq(pan, recognizer)
            })
    })
}
