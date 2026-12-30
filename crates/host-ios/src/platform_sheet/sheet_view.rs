use std::cell::{Cell, OnceCell, RefCell};
use std::ptr::NonNull;

use block2::RcBlock;
use geometry::{Point, Size, pixels_from_f64};
use host_contract::{HitKind, LaidPlatformView, PointerPhase, ScrollAxis, SheetArea};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{
    UIColor, UIEvent, UIGestureRecognizer, UIPanGestureRecognizer, UIResponder, UIScrollView,
    UITouch, UIView, UIViewAutoresizing, UIViewController, UIViewControllerTransitionCoordinator,
    UIViewControllerTransitionCoordinatorContext,
};

use crate::frame_drawing::UpperSurfaceHolders;
use crate::keyboard_following::KeyboardGuideView;
use crate::platform_views_in_place::PlatformViewsInPlace;
use crate::scroll_view::{HostScrollView, insets, is_pan_of_a_scroll_view, pan_is_across};
use crate::sheet_fingers::SheetFingers;
use crate::text_input_view::{TextInputView, finger_event, tell_watcher_of_touch, touch_id};

pub struct SheetViewIvars {
    scroll_view: Weak<HostScrollView>,
    fingers: RefCell<SheetFingers>,
    leaving: Cell<bool>,
    text_input_view: OnceCell<Retained<TextInputView>>,
    over_selection_view: Retained<UIView>,
    views_in_place: OnceCell<PlatformViewsInPlace>,
    keyboard_guide: OnceCell<KeyboardGuideView>,
    height_under_keyboard_as_told: Cell<f64>,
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
            (is_pan_of_a_scroll_view(recognizer) || self.lets_pan_begin(recognizer))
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

fn add_filling(sheet: &SheetView, view: &UIView) {
    view.setFrame(sheet.bounds());
    view.setAutoresizingMask(
        UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
    );
    sheet.addSubview(view);
}

impl SheetView {
    /// The view inside the platform sheet that `scroll_view`'s app draws in. Each of its layout passes tells the app
    /// how large the sheet area is and how much of it the keyboard covers, and every finger on it is the app's. A text
    /// input view covers it, for the text in the sheet. The scroll views of the sheet's scrollers lie over both, and
    /// pass it their fingers. Over them lies a view for what the app draws over the platform's selection views, which
    /// takes no finger, and then the platform's paste controls and segmented controls.
    pub fn new(mtm: MainThreadMarker, scroll_view: &HostScrollView) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SheetViewIvars {
            scroll_view: Weak::from(scroll_view),
            fingers: RefCell::new(SheetFingers::default()),
            leaving: Cell::new(false),
            text_input_view: OnceCell::new(),
            over_selection_view: UIView::new(mtm),
            views_in_place: OnceCell::new(),
            keyboard_guide: OnceCell::new(),
            height_under_keyboard_as_told: Cell::new(0.0),
        });
        // SAFETY: `init` is UIView's initialiser that takes no arguments, and gives a view with an empty frame.
        let view: Retained<Self> = unsafe { msg_send![super(this), init] };
        if !the_sheet_has_a_background_of_glass() {
            view.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        }
        view.setMultipleTouchEnabled(true);
        let text_input_view = TextInputView::in_sheet(mtm, scroll_view, &view);
        add_filling(&view, &text_input_view);
        let over_selection_view = &view.ivars().over_selection_view;
        over_selection_view.setUserInteractionEnabled(false);
        add_filling(&view, over_selection_view);
        let views_in_place = PlatformViewsInPlace::on(&view, &text_input_view, mtm);
        let _ = view.ivars().views_in_place.set(views_in_place);
        let _ = view.ivars().text_input_view.set(text_input_view);
        let _ = (view.ivars().keyboard_guide).set(KeyboardGuideView::install(&view));
        view
    }

    /// The text input view for the text in the sheet.
    pub fn text_input_view(&self) -> Option<&TextInputView> {
        self.ivars().text_input_view.get().map(|view| &**view)
    }

    /// The views that hold the upper surfaces of what the app draws in the sheet.
    pub fn upper_surface_holders(&self) -> UpperSurfaceHolders<'_> {
        let ivars = self.ivars();
        UpperSurfaceHolders {
            over_selection: &ivars.over_selection_view,
            in_place: ivars.views_in_place.get(),
        }
    }

    /// Puts `scroll_view`, of a scroller of the sheet's, over the text input view and under what goes over the
    /// selection views. This view has its pan, which so hears of a finger on a segmented control over it too.
    pub fn hold_scroll_view(&self, scroll_view: &UIScrollView) {
        self.insertSubview_belowSubview(scroll_view, &self.ivars().over_selection_view);
        self.addGestureRecognizer(&scroll_view.panGestureRecognizer());
    }

    /// Lays the platform's paste controls and segmented controls in the sheet as `laid` says, from back to front.
    pub fn place_views_in_place(&self, laid: &[LaidPlatformView]) {
        if let Some(in_place) = self.ivars().views_in_place.get() {
            in_place.place(laid);
        }
    }

    /// Whether the sheet is gone, or goes because the app closed it.
    pub fn is_gone_or_closed(&self) -> bool {
        self.ivars().leaving.get() || self.window().is_none()
    }

    /// Whether the person drags the sheet away. They may still let it go back.
    pub fn is_dragged_away(&self) -> bool {
        self.controller_dragged_away().is_some()
    }

    fn controller_dragged_away(&self) -> Option<Retained<UIViewController>> {
        self.nextResponder()?
            .downcast::<UIViewController>()
            .ok()
            .filter(|controller| controller.isBeingDismissed())
    }

    /// Calls `stayed` if the person, who drags the sheet away now, lets it go back. It gives whether `UIKit` will tell
    /// how the drag ends.
    pub fn follow_drag_away(&self, stayed: impl Fn() + 'static) -> bool {
        let coordinator = self
            .controller_dragged_away()
            .and_then(|controller| controller.transitionCoordinator());
        let Some(coordinator) = coordinator else {
            return false;
        };
        let ended = RcBlock::new(
            move |context: NonNull<
                ProtocolObject<dyn UIViewControllerTransitionCoordinatorContext>,
            >| {
                // SAFETY: `UIKit` calls the block with the transition's context, which lives through the call.
                if unsafe { context.as_ref() }.isCancelled() {
                    stayed();
                }
            },
        );
        let nothing_moves_along = RcBlock::new(
            |_: NonNull<ProtocolObject<dyn UIViewControllerTransitionCoordinatorContext>>| {},
        );
        coordinator.animateAlongsideTransition_completion(Some(&nothing_moves_along), Some(&ended))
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
        let height_under_keyboard = self.height_under_keyboard();
        self.ivars()
            .height_under_keyboard_as_told
            .set(height_under_keyboard);
        let told = scroll_view.tell_of_sheet(area, pixels_from_f64(height_under_keyboard));
        if !told {
            self.setNeedsLayout();
        }
        if height_under_keyboard > 0.0 {
            scroll_view.start_following_keyboard();
        }
    }

    fn height_under_keyboard(&self) -> f64 {
        let height = self.bounds().size.height;
        (self.ivars().keyboard_guide.get()).map_or(0.0, |guide| guide.height_covered_of(height))
    }

    /// Tells the app how much of the sheet the on-screen keyboard covers as it is on screen now, if that changed since
    /// it was last told. While it changes, the scroll view goes on reading the keyboard at each screen refresh.
    pub fn report_keyboard(&self) {
        let told = self.ivars().height_under_keyboard_as_told.get();
        if self.height_under_keyboard().total_cmp(&told).is_ne() {
            self.report_area();
        }
    }

    /// Whether the platform's gesture `recognizer`, such as its drag of the sheet, may begin with the fingers that are
    /// on this view or on a scroll view in it.
    pub fn lets_pan_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
        let object: &AnyObject = recognizer.as_ref();
        object.downcast_ref::<UIPanGestureRecognizer>().is_none()
            || (self.ivars().fingers.borrow().let_the_sheet_be_dragged()
                && !self.selection_has_a_finger()
                && !pan_is_across(recognizer, self, ScrollAxis::Vertical))
    }

    /// Whether a scroll view in this view that scrolls along `axis` may pan with the fingers on it.
    pub fn lets_scroller_pan(&self, axis: ScrollAxis) -> bool {
        self.ivars().fingers.borrow().let_a_scroller_pan(axis) && !self.selection_has_a_finger()
    }

    fn selection_has_a_finger(&self) -> bool {
        (self.text_input_view()).is_some_and(TextInputView::finger_drags_selection)
    }

    /// Passes the app the fingers on this view, or on a scroll view in it, but for those that the text input view
    /// passes to the app itself and hands on to this view after that.
    pub fn pass_on(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>, phase: PointerPhase) {
        let passed_on: Vec<_> = (touches.iter())
            .filter(|touch| (self.ivars().fingers.borrow()).sheet_passes_on(touch_id(touch)))
            .collect();
        if passed_on.is_empty() {
            return;
        }
        tell_watcher_of_touch(event, phase);
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        for touch in passed_on {
            self.follow_touch(&touch, phase);
            let pointer = finger_event(&touch, phase, self.place_of(&touch));
            let _ = scroll_view.with_host(|host, now| host.send_pointer(pointer, now));
        }
    }

    /// Notes where the fingers on the text input view are, which passes them to the app itself, for the pans of the
    /// sheet and of its scrollers.
    pub fn follow_fingers_on_text(&self, touches: &NSSet<UITouch>, phase: PointerPhase) {
        for touch in touches {
            self.follow_touch(&touch, phase);
            if phase == PointerPhase::Down {
                (self.ivars().fingers.borrow_mut()).note_on_the_text(touch_id(&touch));
            }
        }
    }

    fn place_of(&self, touch: &UITouch) -> Point {
        let in_view = touch.locationInView(Some(self));
        SheetArea::in_app_area_coordinates(Point::new(
            pixels_from_f64(in_view.x),
            pixels_from_f64(in_view.y),
        ))
    }

    fn follow_touch(&self, touch: &UITouch, phase: PointerPhase) {
        let place = self.place_of(touch);
        if phase != PointerPhase::Down {
            self.follow_finger(touch_id(touch), place, phase);
            return;
        }
        let (kind, axes_of_scrollers) = (self.ivars().scroll_view.load())
            .and_then(|scroll_view| {
                scroll_view.with_host(|host, _| {
                    let axes_there = (host.scrollers().into_iter())
                        .filter(|scroller| scroller.region.contains(place))
                        .map(|scroller| scroller.axis)
                        .collect();
                    (host.hit_kind(place), axes_there)
                })
            })
            .unwrap_or((HitKind::Background, Vec::new()));
        let mut fingers = self.ivars().fingers.borrow_mut();
        fingers.went_down(touch_id(touch), place, kind, &axes_of_scrollers);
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

fn the_sheet_has_a_background_of_glass() -> bool {
    objc2::available!(ios = 26.0)
}
