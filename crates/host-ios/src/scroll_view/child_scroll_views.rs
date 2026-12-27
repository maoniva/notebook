use host_contract::{ScrollAxis, ScrollBar, Scroller, ScrollerMotion};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{
    UIColor, UIEvent, UIGestureRecognizer, UIResponder, UIScrollView,
    UIScrollViewContentInsetAdjustmentBehavior, UITouch, UIView,
};

use super::HostScrollView;
use super::notebook_pan::pan_is_across;
use crate::text_input_view::TextInputView;
use host_apple::ChildScrollView;

pub struct ChildScrollViewIvars {
    text_input_view: Weak<TextInputView>,
    axis: ScrollAxis,
    refused_across: std::cell::Cell<bool>,
}

define_class!(
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostChildScrollView"]
    #[ivars = ChildScrollViewIvars]
    pub struct HostChildScrollView;

    impl HostChildScrollView {
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            let own_pan: &UIGestureRecognizer = &self.panGestureRecognizer();
            let view: &UIView = self.as_ref();
            let across =
                std::ptr::eq(own_pan, recognizer) && pan_is_across(recognizer, view, self.ivars().axis);
            let kept_by_app = self
                .ivars()
                .text_input_view
                .load()
                .is_some_and(|view| view.app_keeps_pan(&self.panGestureRecognizer(), recognizer));
            // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView
            // as here, and is called with the argument UIKit passed.
            // Prototype: once a finger went across, the sheet's pan does not take it either, until the next touch.
            if across {
                self.ivars().refused_across.set(true);
            }
            let held_across = !std::ptr::eq(own_pan, recognizer)
                && (self.ivars().refused_across.get() || pan_is_across(own_pan, view, self.ivars().axis));
            let lets = !across
                && !held_across
                && !kept_by_app
                && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] };
            crate::sheet_prototype::note_gesture("child scroll view", recognizer, lets);
            lets
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.ivars().refused_across.set(false);
            if let Some(view) = self.ivars().text_input_view.load() {
                view.touches_down(touches, event);
            }
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            if let Some(view) = self.ivars().text_input_view.load() {
                view.touches_moved_on(touches, event);
            }
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            if let Some(view) = self.ivars().text_input_view.load() {
                view.touches_up(touches, event, false);
            }
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            if let Some(view) = self.ivars().text_input_view.load() {
                view.touches_up(touches, event, true);
            }
        }
    }
);

/// The scroll views of the scrollers inside the window's first scroll view, one for each child scroller the app sets: a
/// subview of the parent, put at its region plus the parent's offset in each layout pass, so that UIKit gives the
/// parent a pan across the child's axis. A touch on one reaches the app as a touch on the text input view does, and
/// its pan, once it begins, cancels it.
pub type ChildScrollViews = host_apple::ChildScrollViews<UiKitChild>;

/// The `UIScrollView` of one child scroller, with the axis it scrolls along.
pub struct UiKitChild {
    axis: ScrollAxis,
    view: Retained<HostChildScrollView>,
}

impl ChildScrollView for UiKitChild {
    fn scroller_offset(&self) -> f64 {
        let offset = self.view.contentOffset();
        match self.axis {
            ScrollAxis::Horizontal => offset.x,
            ScrollAxis::Vertical => offset.y,
        }
    }

    fn motion(&self) -> ScrollerMotion {
        if self.view.isDecelerating() {
            ScrollerMotion::Decelerating
        } else if self.view.isDragging() {
            ScrollerMotion::Dragging
        } else {
            ScrollerMotion::Settled
        }
    }

    fn take_away(&self) {
        self.view.removeFromSuperview();
    }
}

/// What the iOS host does with its child scroll views beyond what every Apple host does.
pub trait UiKitChildScrollViews {
    /// Makes the scroll view of `scroller` inside `parent` if there is none, and applies the change to it.
    fn apply_scroller(&mut self, parent: &HostScrollView, scroller: Scroller, offset_moved: bool);
    /// Puts each child scroll view over its region, at the parent's offset `parent_offset`, where the parent shows
    /// its content.
    fn place(&self, parent_offset: CGPoint);
    /// Whether a finger is on one of them, or one of them moves.
    fn any_held_or_moving(&self) -> bool;
    /// The scroll view of each that scrolls up and down, with its height in points.
    fn vertical_scroll_views(&self) -> Vec<(Retained<UIScrollView>, f64)>;
}

impl UiKitChildScrollViews for ChildScrollViews {
    fn apply_scroller(&mut self, parent: &HostScrollView, scroller: Scroller, offset_moved: bool) {
        let child = self.set(&scroller, || UiKitChild {
            axis: scroller.axis,
            view: make_child(parent, scroller),
        });
        let (width, height) = (
            f64::from(scroller.region.size.width),
            f64::from(scroller.region.size.height),
        );
        child.view.setContentSize(match scroller.axis {
            ScrollAxis::Horizontal => CGSize::new(scroller.extent, height),
            ScrollAxis::Vertical => CGSize::new(width, scroller.extent),
        });
        if offset_moved {
            let offset = match scroller.axis {
                ScrollAxis::Horizontal => CGPoint::new(scroller.scroller_offset, 0.0),
                ScrollAxis::Vertical => CGPoint::new(0.0, scroller.scroller_offset),
            };
            child.view.setContentOffset_animated(offset, false);
        }
    }

    fn place(&self, parent_offset: CGPoint) {
        for (child, region) in self.with_regions() {
            let frame = CGRect::new(
                CGPoint::new(
                    f64::from(region.origin.x) + parent_offset.x,
                    f64::from(region.origin.y) + parent_offset.y,
                ),
                CGSize::new(f64::from(region.size.width), f64::from(region.size.height)),
            );
            if child.view.frame() != frame {
                child.view.setFrame(frame);
            }
        }
    }

    fn any_held_or_moving(&self) -> bool {
        self.with_regions().any(|(child, _)| {
            child.view.isTracking() || child.view.isDragging() || child.view.isDecelerating()
        })
    }

    fn vertical_scroll_views(&self) -> Vec<(Retained<UIScrollView>, f64)> {
        self.with_regions()
            .filter(|(child, _)| child.axis == ScrollAxis::Vertical)
            .map(|(child, region)| {
                (
                    Retained::into_super(child.view.clone()),
                    f64::from(region.size.height),
                )
            })
            .collect()
    }
}

fn make_child(parent: &HostScrollView, scroller: Scroller) -> Retained<HostChildScrollView> {
    let mtm: MainThreadMarker = parent.mtm();
    let text_input_view = parent
        .text_input_view()
        .map_or_else(Weak::default, Weak::from);
    let this = HostChildScrollView::alloc(mtm).set_ivars(ChildScrollViewIvars {
        text_input_view,
        axis: scroller.axis,
        refused_across: std::cell::Cell::new(false),
    });
    // SAFETY: `initWithFrame:` is UIScrollView's designated initialiser, and takes a rectangle.
    let view: Retained<HostChildScrollView> =
        unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
    let bar = scroller.scroll_bar == ScrollBar::Shown;
    view.setBackgroundColor(Some(&UIColor::clearColor()));
    view.setDelaysContentTouches(false);
    view.setAlwaysBounceHorizontal(scroller.axis == ScrollAxis::Horizontal);
    view.setAlwaysBounceVertical(scroller.axis == ScrollAxis::Vertical);
    view.setShowsHorizontalScrollIndicator(bar && scroller.axis == ScrollAxis::Horizontal);
    view.setShowsVerticalScrollIndicator(bar && scroller.axis == ScrollAxis::Vertical);
    view.setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);
    let delegate = parent.as_delegate();
    // SAFETY: the scroll view holds its delegate weakly, so the delegate must outlive it: the delegate is the parent,
    // which holds the child as a subview.
    unsafe { view.setDelegate(Some(delegate)) };
    parent.addSubview(&view);
    view
}
