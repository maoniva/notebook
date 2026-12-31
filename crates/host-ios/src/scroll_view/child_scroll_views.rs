use std::cell::RefCell;

use host_contract::{PointerPhase, ScrollAxis, ScrollBar, Scroller, ScrollerMotion, ScrollerName};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{
    UIColor, UIEvent, UIGestureRecognizer, UIResponder, UIScrollView,
    UIScrollViewContentInsetAdjustmentBehavior, UITouch, UIView,
};

use super::HostScrollView;
use super::notebook_pan::pan_is_across;
use super::scroller_applying::set_content_size_keeping_offset;
use super::scroller_area::{PanAsking, ScrollerArea};
use crate::platform_sheet::SheetView;
use crate::platform_views_in_place::HostSegmentedControl;
use host_apple::ChildScrollView;

pub struct ChildScrollViewIvars {
    area: RefCell<Option<ScrollerArea>>,
    axis: ScrollAxis,
}

define_class!(
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostChildScrollView"]
    #[ivars = ChildScrollViewIvars]
    pub struct HostChildScrollView;

    impl HostChildScrollView {
        #[unsafe(method_id(hitTest:withEvent:))]
        fn hit_test(&self, point: CGPoint, event: Option<&UIEvent>) -> Option<Retained<UIView>> {
            if self.lies_over_text_at(point) {
                None
            } else {
                // SAFETY: `hitTest:withEvent:` takes a point and an optional event and returns an optional view, on
                // UIView as here, and is called with the arguments UIKit passed.
                unsafe { msg_send![super(self), hitTest: point, withEvent: event] }
            }
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            let axis = self.ivars().axis;
            let pan = PanAsking {
                recognizer,
                scroll_view: self,
                axis,
            };
            let across = pan.is_the_scroll_views_own() && pan_is_across(recognizer, self, axis);
            let kept_by_app = !self.with_area(|area| area.lets_begin(&pan)).unwrap_or(true);
            // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIScrollView
            // as here, and is called with the argument UIKit passed.
            !across
                && !kept_by_app
                && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
        }

        #[unsafe(method(gestureRecognizer:shouldReceiveTouch:))]
        fn gesture_recognizer_should_receive_touch(
            &self,
            recognizer: &UIGestureRecognizer,
            touch: &UITouch,
        ) -> bool {
            let own_pan: &UIGestureRecognizer = &self.panGestureRecognizer();
            // SAFETY: `gestureRecognizer:shouldReceiveTouch:` takes a gesture recognizer and a touch and returns a
            // `BOOL`, on UIScrollView as here, which is its pan's delegate, and is called with the arguments UIKit
            // passed.
            (!std::ptr::eq(own_pan, recognizer) || self.pan_may_follow(touch))
                && unsafe { msg_send![super(self), gestureRecognizer: recognizer, shouldReceiveTouch: touch] }
        }

        #[unsafe(method(touchesShouldCancelInContentView:))]
        fn touches_should_cancel(&self, _touched: &UIView) -> bool {
            true
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.hand_on(touches, event, PointerPhase::Down);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.hand_on(touches, event, PointerPhase::Move);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.hand_on(touches, event, PointerPhase::Up);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.hand_on(touches, event, PointerPhase::Cancel);
        }
    }
);

impl HostChildScrollView {
    fn with_area<R>(&self, call: impl FnOnce(&ScrollerArea) -> R) -> Option<R> {
        let area = self.ivars().area.borrow().clone();
        area.as_ref().map(call)
    }

    fn hand_on(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>, phase: PointerPhase) {
        self.with_area(|area| area.pass_on(touches, event, phase));
    }

    fn lies_over_text_at(&self, point: CGPoint) -> bool {
        self.with_area(|area| area.has_text_at(point, self))
            .unwrap_or(false)
    }

    fn put_in(&self, area: ScrollerArea) {
        area.hold(self);
        *self.ivars().area.borrow_mut() = Some(area);
    }

    fn is_frontmost_of_its_axis_at(&self, touch: &UITouch) -> bool {
        let Some(content) = self.superview() else {
            return false;
        };
        (content.subviews().iter())
            .filter_map(|view| view.downcast::<Self>().ok())
            .filter(|child| {
                child.ivars().axis == self.ivars().axis
                    && child.pointInside_withEvent(touch.locationInView(Some(child)), None)
            })
            .last()
            .is_some_and(|front| std::ptr::eq(&raw const *front, self))
    }

    fn pan_may_follow(&self, touch: &UITouch) -> bool {
        let view: &UIView = self.as_ref();
        let within = view.pointInside_withEvent(touch.locationInView(Some(view)), None);
        let on_own_or_covering_view = touch.view().is_some_and(|touched| {
            touched.isDescendantOfView(view)
                || (is_in_segmented_control(&touched) && self.is_frontmost_of_its_axis_at(touch))
                || (self.ivars().axis == ScrollAxis::Horizontal
                    && (view.superview())
                        .is_some_and(|parent| !touched.isDescendantOfView(&parent)))
        });
        within && on_own_or_covering_view
    }
}

/// The scroll views of the scrollers inside the window's first scroll view, one for each child scroller the app sets.
///
/// Each is put into the area its region lies in ([`ScrollerArea`]) in each layout pass. In the app area it is a
/// subview of the parent, put at its region plus the parent's offset, so that UIKit gives the parent a pan across the
/// child's axis. A touch on one reaches the app as a touch on the area does, and its pan, once it begins, cancels it.
/// Where the app draws text over one, as the search field over the note list, the touch goes to the area's text input
/// view, whose text gestures see only its own touches, and no pan of the child's begins there.
///
/// Its pan lies on the view that holds the area's views of the platform's, and begins on a `UIControl` as on any
/// other view. So it hears of a finger that goes down on a segmented control over it, and follows that one only where
/// it is the frontmost there of the area's scrollers along its axis, those made later lying in front. The pan of one
/// of the app area that scrolls sideways follows one on any view laid over every scroll view, as the platform's paste
/// control is over the toolbar's row.
///
/// `UIKit` scrolls one in the platform sheet, and drags the sheet with a finger that goes down from its top.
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
        let pan = self.view.panGestureRecognizer();
        if let Some(view) = pan.view() {
            view.removeGestureRecognizer(&pan);
        }
        self.view.removeFromSuperview();
    }
}

/// What the iOS host does with its child scroll views beyond what every Apple host does.
pub trait UiKitChildScrollViews {
    /// Makes the scroll view of `scroller` inside `parent` if there is none, and applies the change to it.
    fn apply_scroller(&mut self, parent: &HostScrollView, scroller: Scroller, offset_moved: bool);
    /// Puts each child scroll view over its region in the area that holds it: `parent`'s, where it shows its content, or
    /// that of `sheet`, the view of the platform sheet that shows.
    fn place(&self, parent: &HostScrollView, sheet: Option<&SheetView>);
    /// Whether a finger is on one of them, or one of them moves.
    fn any_held_or_moving(&self) -> bool;
    /// The scroll view of each that scrolls up and down, with its height in points.
    fn vertical_scroll_views(&self) -> Vec<(Retained<UIScrollView>, f64)>;
    /// The scroll view of the scroller `name`, if there is one.
    fn scroll_view_named(&self, name: ScrollerName) -> Option<Retained<UIScrollView>>;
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
        let content_size = match scroller.axis {
            ScrollAxis::Horizontal => CGSize::new(scroller.extent, height),
            ScrollAxis::Vertical => CGSize::new(width, scroller.extent),
        };
        set_content_size_keeping_offset(&child.view, content_size);
        if offset_moved {
            let offset = match scroller.axis {
                ScrollAxis::Horizontal => CGPoint::new(scroller.scroller_offset, 0.0),
                ScrollAxis::Vertical => CGPoint::new(0.0, scroller.scroller_offset),
            };
            child.view.setContentOffset_animated(offset, false);
        }
    }

    fn place(&self, parent: &HostScrollView, sheet: Option<&SheetView>) {
        for (child, region) in self.with_regions() {
            if let Some(area) = ScrollerArea::holding(region, parent, sheet) {
                let frame = area.frame_of(region, parent.contentOffset());
                child.view.put_in(area);
                move_keeping_drag(&child.view, frame);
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

    fn scroll_view_named(&self, name: ScrollerName) -> Option<Retained<UIScrollView>> {
        self.scroll_view(name)
            .map(|child| Retained::into_super(child.view.clone()))
    }
}

fn is_in_segmented_control(touched: &UIView) -> bool {
    touched.downcast_ref::<HostSegmentedControl>().is_some()
        || (touched.superview()).is_some_and(|around| is_in_segmented_control(&around))
}

fn move_keeping_drag(view: &HostChildScrollView, frame: CGRect) {
    let frame_before = view.frame();
    if frame_before == frame {
        return;
    }
    if frame_before.size == frame.size {
        view.setCenter(CGPoint::new(
            frame.origin.x + frame.size.width / 2.0,
            frame.origin.y + frame.size.height / 2.0,
        ));
    } else {
        view.setFrame(frame);
    }
}

fn make_child(parent: &HostScrollView, scroller: Scroller) -> Retained<HostChildScrollView> {
    let mtm: MainThreadMarker = parent.mtm();
    let this = HostChildScrollView::alloc(mtm).set_ivars(ChildScrollViewIvars {
        area: RefCell::new(None),
        axis: scroller.axis,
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
    // SAFETY: `UIScrollView` declares its delegate as a zeroing weak property, so it reads none once the parent, which is
    // the delegate, is gone, whichever view the child lies in and however long that view keeps it.
    unsafe { view.setDelegate(Some(delegate)) };
    view
}
