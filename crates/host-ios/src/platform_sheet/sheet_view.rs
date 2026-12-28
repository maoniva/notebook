use std::cell::{Cell, RefCell};

use geometry::{Point, Size, pixels_from_f64};
use host_contract::{HitKind, PointerPhase, ScrollAxis, SheetArea};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{
    UIColor, UIEvent, UIGestureRecognizer, UIPanGestureRecognizer, UIResponder, UITouch, UIView,
};

use crate::scroll_view::{HostScrollView, insets, pan_is_across};
use crate::sheet_fingers::SheetFingers;
use crate::text_input_view::{finger_event, tell_watcher_of_touch, touch_id};

pub struct SheetViewIvars {
    scroll_view: Weak<HostScrollView>,
    fingers: RefCell<SheetFingers>,
    leaving: Cell<bool>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostSheetView"]
    #[ivars = SheetViewIvars]
    pub struct SheetView;

    impl SheetView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: `layoutSubviews` takes no arguments and returns nothing, on UIView as here.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            self.report_area();
        }

        #[unsafe(method(safeAreaInsetsDidChange))]
        fn safe_area_insets_did_change(&self) {
            // SAFETY: `safeAreaInsetsDidChange` takes no arguments and returns nothing, on UIView as here.
            let () = unsafe { msg_send![super(self), safeAreaInsetsDidChange] };
            self.setNeedsLayout();
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIView as
            // here, and is called with the argument UIKit passed.
            self.lets_pan_begin(recognizer)
                && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.pass_on(touches, event, PointerPhase::Down);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.pass_on(touches, event, PointerPhase::Move);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.pass_on(touches, event, PointerPhase::Up);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.pass_on(touches, event, PointerPhase::Cancel);
        }
    }
);

impl SheetView {
    /// The view inside the platform sheet that `scroll_view`'s app draws in. Each of its layout passes tells the app
    /// how large the sheet area is, and every finger on it is the app's. The scroll views of the sheet's scrollers lie
    /// over it, and pass it their fingers.
    pub fn new(mtm: MainThreadMarker, scroll_view: &HostScrollView) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SheetViewIvars {
            scroll_view: Weak::from(scroll_view),
            fingers: RefCell::new(SheetFingers::default()),
            leaving: Cell::new(false),
        });
        // SAFETY: `init` is UIView's initialiser that takes no arguments, and gives a view with an empty frame.
        let view: Retained<Self> = unsafe { msg_send![super(this), init] };
        view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        view.setMultipleTouchEnabled(true);
        view
    }

    /// Tells the app nothing more of this view, which leaves the screen.
    pub fn leave(&self) {
        self.ivars().leaving.set(true);
        self.setUserInteractionEnabled(false);
    }

    fn report_area(&self) {
        let size = self.bounds().size;
        let is_laid_out = size.width > 0.0 && size.height > 0.0 && self.window().is_some();
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        if self.ivars().leaving.get() || !is_laid_out {
            return;
        }
        let area = SheetArea {
            size: Size::new(pixels_from_f64(size.width), pixels_from_f64(size.height)),
            covered: insets(self.safeAreaInsets()),
        };
        let told = scroll_view.with_host(|host, now| host.set_sheet(area, now));
        if told.is_none() {
            self.setNeedsLayout();
        }
    }

    /// Whether the platform's gesture `recognizer`, such as its drag of the sheet, may begin with the fingers that are on
    /// this view or on a scroll view in it.
    pub fn lets_pan_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
        let object: &AnyObject = recognizer.as_ref();
        object.downcast_ref::<UIPanGestureRecognizer>().is_none()
            || (self.ivars().fingers.borrow().let_the_sheet_be_dragged()
                && !pan_is_across(recognizer, self, ScrollAxis::Vertical))
    }

    /// Whether a scroll view in this view that scrolls along `axis` may pan with the fingers on it.
    pub fn lets_scroller_pan(&self, axis: ScrollAxis) -> bool {
        self.ivars().fingers.borrow().let_a_scroller_pan(axis)
    }

    /// Passes the app the fingers on this view, or on a scroll view in it.
    pub fn pass_on(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>, phase: PointerPhase) {
        tell_watcher_of_touch(event);
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        for touch in touches {
            let in_view = touch.locationInView(Some(self));
            let place = SheetArea::in_app_area_coordinates(Point::new(
                pixels_from_f64(in_view.x),
                pixels_from_f64(in_view.y),
            ));
            if phase == PointerPhase::Down {
                let (kind, over_scroller) = scroll_view
                    .with_host(|host, _| {
                        let mut scrollers = host.scrollers().into_iter();
                        let over_scroller = scrollers.any(|kept| kept.region.contains(place));
                        (host.hit_kind(place), over_scroller)
                    })
                    .unwrap_or((HitKind::Background, false));
                let mut fingers = self.ivars().fingers.borrow_mut();
                fingers.went_down(touch_id(&touch), place, kind, over_scroller);
            } else {
                self.follow_finger(touch_id(&touch), place, phase);
            }
            let pointer = finger_event(&touch, phase, place);
            let _ = scroll_view.with_host(|host, now| host.send_pointer(pointer, now));
        }
    }

    fn follow_finger(&self, id: usize, place: Point, phase: PointerPhase) {
        let mut fingers = self.ivars().fingers.borrow_mut();
        match phase {
            PointerPhase::Move => fingers.moved(id, place),
            PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave => fingers.lifted(id),
            PointerPhase::Down | PointerPhase::Enter => {}
        }
    }
}
