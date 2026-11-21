use geometry::Rect;
use host_contract::{App, HostTime, ScrollAxis, ScrollBar, Scroller, ScrollerMotion, ScrollerName};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{UIColor, UIEvent, UIResponder, UIScrollView, UITouch, UIView};

use super::HostScrollView;
use crate::apple::{ScrollViewPlace, ScrollerHost};
use crate::ios::text_input_view::TextInputView;

pub struct ChildScrollViewIvars {
    text_input_view: Weak<TextInputView>,
}

define_class!(
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostChildScrollView"]
    #[ivars = ChildScrollViewIvars]
    pub struct HostChildScrollView;

    impl HostChildScrollView {
        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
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
#[derive(Default)]
pub struct ChildScrollViews {
    views: Vec<ChildScrollView>,
}

struct ChildScrollView {
    name: ScrollerName,
    axis: ScrollAxis,
    region: Rect,
    view: Retained<HostChildScrollView>,
}

impl ChildScrollViews {
    /// Tells the app where each child scroll view is and how it moves.
    pub fn report<A: App>(&self, host: &mut ScrollerHost<A>, now: HostTime) {
        for child in &self.views {
            let _ = host.move_scroller(
                ScrollViewPlace {
                    scroller: child.name,
                    scroller_offset: offset_of(&child.view, child.axis),
                    motion: motion_of(&child.view),
                },
                now,
            );
        }
    }

    /// Makes the scroll view of `scroller` inside `parent` if there is none, and applies the change to it.
    pub fn set(&mut self, parent: &HostScrollView, scroller: Scroller, offset_moved: bool) {
        if !self.views.iter().any(|child| child.name == scroller.name) {
            let view = make_child(parent, scroller);
            self.views.push(ChildScrollView {
                name: scroller.name,
                axis: scroller.axis,
                region: scroller.region,
                view,
            });
        }
        let Some(child) = self
            .views
            .iter_mut()
            .find(|child| child.name == scroller.name)
        else {
            return;
        };
        child.region = scroller.region;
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

    /// Takes the scroll view of `name` away, if there is one.
    pub fn remove(&mut self, name: ScrollerName) {
        self.views.retain(|child| {
            let kept = child.name != name;
            if !kept {
                child.view.removeFromSuperview();
            }
            kept
        });
    }

    /// Puts each child scroll view over its region, at the parent's offset `parent_offset`, where the parent shows
    /// its content.
    pub fn place(&self, parent_offset: CGPoint) {
        for child in &self.views {
            let frame = CGRect::new(
                CGPoint::new(
                    f64::from(child.region.origin.x) + parent_offset.x,
                    f64::from(child.region.origin.y) + parent_offset.y,
                ),
                CGSize::new(
                    f64::from(child.region.size.width),
                    f64::from(child.region.size.height),
                ),
            );
            if child.view.frame() != frame {
                child.view.setFrame(frame);
            }
        }
    }

    /// Each child scroll view's scroller, with how far it is moved from its start.
    pub fn offsets(&self) -> Vec<(ScrollerName, f64)> {
        self.views
            .iter()
            .map(|child| (child.name, offset_of(&child.view, child.axis)))
            .collect()
    }

    /// Whether a finger is on one of them, or one of them moves.
    pub fn any_held_or_moving(&self) -> bool {
        self.views.iter().any(|child| {
            child.view.isTracking() || child.view.isDragging() || child.view.isDecelerating()
        })
    }
}

fn make_child(parent: &HostScrollView, scroller: Scroller) -> Retained<HostChildScrollView> {
    let mtm: MainThreadMarker = parent.mtm();
    let text_input_view = parent
        .text_input_view()
        .map_or_else(Weak::default, Weak::from);
    let this = HostChildScrollView::alloc(mtm).set_ivars(ChildScrollViewIvars { text_input_view });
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
    let delegate = parent.as_delegate();
    // SAFETY: the scroll view holds its delegate weakly, so the delegate must outlive it: the delegate is the parent,
    // which holds the child as a subview.
    unsafe { view.setDelegate(Some(delegate)) };
    parent.addSubview(&view);
    view
}

fn offset_of(view: &UIScrollView, axis: ScrollAxis) -> f64 {
    let offset = view.contentOffset();
    match axis {
        ScrollAxis::Horizontal => offset.x,
        ScrollAxis::Vertical => offset.y,
    }
}

fn motion_of(view: &UIScrollView) -> ScrollerMotion {
    if view.isDecelerating() {
        ScrollerMotion::Decelerating
    } else if view.isDragging() {
        ScrollerMotion::Dragging
    } else {
        ScrollerMotion::Settled
    }
}
