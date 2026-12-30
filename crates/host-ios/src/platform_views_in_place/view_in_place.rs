use std::cell::RefCell;

use geometry::{Point, Rect, Scaling};
use host_contract::{
    LaidPlatformView, PasteControlColours, PlatformView, RoundedClip, ScrollAxis, SlotKey,
};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_core_foundation::{CGAffineTransform, CGFloat, CGPoint, CGRect};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIColor, UIEvent, UIGestureRecognizer, UIGestureRecognizerDelegate, UIPanGestureRecognizer,
    UIPasteControl, UIResponder, UIView,
};

use super::paste_control::paste_control;
use super::segmented_control::HostSegmentedControl;
use crate::scroll_view::{moved_rect, pan_is_across};
use crate::text_input_place::TextInputPlace;
use crate::text_input_view::TextInputView;

struct ShownPartIvars {
    place: TextInputPlace,
    pan_to_nowhere: Retained<UIPanGestureRecognizer>,
    target: Weak<TextInputView>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostShownPart"]
    #[ivars = ShownPartIvars]
    struct ShownPart;

    impl ShownPart {
        #[unsafe(method_id(hitTest:withEvent:))]
        fn hit_test(&self, point: CGPoint, event: Option<&UIEvent>) -> Option<Retained<UIView>> {
            // SAFETY: `hitTest:withEvent:` takes a point and an optional event and returns an optional view, on
            // UIView as here, and is called with the arguments UIKit passed.
            let hit: Option<Retained<UIView>> =
                unsafe { msg_send![super(self), hitTest: point, withEvent: event] };
            hit.filter(|_| !self.app_takes_finger(point))
        }
    }

    unsafe impl NSObjectProtocol for ShownPart {}

    unsafe impl UIGestureRecognizerDelegate for ShownPart {
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            self.ivars().place == TextInputPlace::SheetArea
                || pan_is_across(recognizer, self, ScrollAxis::Horizontal)
        }
    }
);

impl ShownPart {
    fn new(mtm: MainThreadMarker, target: &TextInputView) -> Retained<Self> {
        // SAFETY: a gesture recognizer may be made with no target and no action.
        let pan = unsafe {
            UIPanGestureRecognizer::initWithTarget_action(
                UIPanGestureRecognizer::alloc(mtm),
                None,
                None,
            )
        };
        let this = Self::alloc(mtm).set_ivars(ShownPartIvars {
            place: target.place(),
            pan_to_nowhere: pan.clone(),
            target: Weak::from(target),
        });
        // SAFETY: `initWithFrame:` is UIView's designated initialiser, and takes a rectangle.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        pan.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        view.addGestureRecognizer(&pan);
        view
    }

    fn take_pans_from_control(&self, takes: bool) {
        self.ivars().pan_to_nowhere.setEnabled(takes);
    }

    fn app_takes_finger(&self, point: CGPoint) -> bool {
        self.ivars().target.load().is_some_and(|target| {
            let in_target = target.convertPoint_fromView(point, Some(self));
            target.takes_finger_from_platform_view(in_target)
        })
    }
}

enum Control {
    Paste {
        control: Retained<UIPasteControl>,
        colours: PasteControlColours,
    },
    Segmented(Retained<HostSegmentedControl>),
}

impl Control {
    fn for_slot(
        slot: SlotKey,
        view: &PlatformView,
        target: &TextInputView,
        mtm: MainThreadMarker,
    ) -> Option<Self> {
        match view {
            PlatformView::PasteControl(colours) => Some(Self::Paste {
                control: paste_control(*colours, target, mtm),
                colours: *colours,
            }),
            PlatformView::SegmentedControl(content) => Some(Self::Segmented(
                HostSegmentedControl::new(mtm, slot, content, target),
            )),
            PlatformView::SelectionViews => None,
        }
    }

    fn is_for(&self, view: &PlatformView) -> bool {
        match (self, view) {
            (Self::Paste { colours, .. }, PlatformView::PasteControl(wanted)) => colours == wanted,
            (Self::Segmented(control), PlatformView::SegmentedControl(content)) => {
                control.is_for(content)
            }
            _ => false,
        }
    }

    fn view(&self) -> &UIView {
        match self {
            Self::Paste { control, .. } => control,
            Self::Segmented(control) => control,
        }
    }
}

/// A view of the platform's over the app's drawing where its slot lays it, such as the toolbar's paste control, whose
/// paste iOS then does not ask the person to allow, or a segmented control of the settings. A tap on the part that shows of
/// a partly clipped one is the platform's too.
///
/// It sits in a view for each clip around it, one inside another, each framed to its clip with its rounded corners. They
/// sit in one view framed to the part of it that shows, so that the clips take no touch beside it. That view has the
/// slot's scaling as its transform and its opacity as its alpha, so it moves and fades with what the app draws around it,
/// and while it takes no touches one goes to the view under it.
///
/// A paste control pastes as a finger lifts, however far it moved, so a pan is taken from it: a sideways one by the
/// toolbar's row under it, and an up-and-down one by a pan of the shown part's own, which does nothing with it. In the
/// platform sheet, where no row lies under it, the shown part's own takes both. A segmented control rules on pans itself.
pub struct ViewInPlace {
    shown_part: Retained<ShownPart>,
    over: Retained<UIView>,
    clips: RefCell<Vec<Retained<UIView>>>,
    control: RefCell<Option<Control>>,
    target: Retained<TextInputView>,
    mtm: MainThreadMarker,
}

impl ViewInPlace {
    /// One that is hidden and in no view yet, whose control tells the app of the person through `target`.
    pub fn new(target: &TextInputView, mtm: MainThreadMarker) -> Self {
        let shown_part = ShownPart::new(mtm, target);
        shown_part.setBackgroundColor(Some(&UIColor::clearColor()));
        shown_part.setHidden(true);
        let over = UIView::new(mtm);
        over.setUserInteractionEnabled(false);
        Self {
            shown_part,
            over,
            clips: RefCell::new(Vec::new()),
            control: RefCell::new(None),
            target: target.retain(),
            mtm,
        }
    }

    /// The view that lies right over it, for what the app draws over it.
    pub fn over(&self) -> &UIView {
        &self.over
    }

    /// Puts it right over `under`, which lies on `root`.
    pub fn put_over(&self, under: &UIView, root: &UIView) {
        root.insertSubview_aboveSubview(&self.shown_part, under);
        root.insertSubview_aboveSubview(&self.over, &self.shown_part);
    }

    /// Hides it, as its slot is gone.
    pub fn hide(&self) {
        self.shown_part.setHidden(true);
    }

    /// Lays it as `laid` says, in the coordinates of the view it lies on, or hides it when none of it shows.
    pub fn place(&self, laid: &LaidPlatformView) {
        let Some(shown) = laid.place.shown() else {
            self.hide();
            return;
        };
        self.nest_in(laid.place.clips.len());
        self.hold_control_for(laid);
        self.shown_part.setTransform(IDENTITY);
        set_frame(&self.shown_part, shown);
        let innermost = self.frame_clips(&laid.place.clips, shown);
        if let Some(control) = &*self.control.borrow() {
            set_frame(control.view(), moved_into(laid.place.rect, innermost));
            if let (Control::Segmented(control), Some(content)) =
                (control, laid.segmented_control_content())
            {
                control.show_chosen(content.chosen);
            }
        }
        self.shown_part
            .setTransform(view_transform_scaling_about(laid.scaling, shown));
        self.shown_part
            .setAlpha(CGFloat::from(laid.opacity) / CGFloat::from(u8::MAX));
        self.shown_part
            .setUserInteractionEnabled(laid.takes_presses);
        self.shown_part.setHidden(false);
    }

    fn nest_in(&self, count: usize) {
        let mut clips = self.clips.borrow_mut();
        if clips.len() == count {
            return;
        }
        let control = self.control.borrow();
        if let Some(control) = &*control {
            control.view().removeFromSuperview();
        }
        if let Some(outermost) = clips.first() {
            outermost.removeFromSuperview();
        }
        *clips = (0..count).map(|_| UIView::new(self.mtm)).collect();
        let mut around: &UIView = &self.shown_part;
        for clip in clips.iter() {
            clip_and_clear(clip);
            around.addSubview(clip);
            around = clip;
        }
        if let Some(control) = &*control {
            around.addSubview(control.view());
        }
    }

    fn frame_clips(&self, clips: &[RoundedClip], shown: Rect) -> Rect {
        let mut around = shown;
        for (view, clip) in self.clips.borrow().iter().zip(clips) {
            set_frame(view, moved_into(clip.rect, around));
            view.layer()
                .setCornerRadius(CGFloat::from(clip.corner_radius));
            around = clip.rect;
        }
        around
    }

    fn hold_control_for(&self, laid: &LaidPlatformView) {
        let mut held = self.control.borrow_mut();
        if held.as_ref().is_some_and(|held| held.is_for(&laid.view)) {
            return;
        }
        if let Some(before) = held.take() {
            before.view().removeFromSuperview();
        }
        *held = Control::for_slot(laid.key, &laid.view, &self.target, self.mtm);
        if let Some(control) = &*held {
            let clips = self.clips.borrow();
            let around: &UIView = clips.last().map_or(&*self.shown_part, |clip| &**clip);
            around.addSubview(control.view());
            self.shown_part
                .take_pans_from_control(matches!(control, Control::Paste { .. }));
        }
    }
}

fn clip_and_clear(view: &UIView) {
    view.setClipsToBounds(true);
    view.setBackgroundColor(Some(&UIColor::clearColor()));
}

fn set_frame(view: &UIView, rect: Rect) {
    let frame = moved_rect(rect, CGPoint::ZERO);
    if view.frame() != frame {
        view.setFrame(frame);
    }
}

const IDENTITY: CGAffineTransform = CGAffineTransform {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    tx: 0.0,
    ty: 0.0,
};

fn view_transform_scaling_about(scaling: Scaling, frame: Rect) -> CGAffineTransform {
    let factor = CGFloat::from(scaling.factor);
    let middle_x = CGFloat::from(frame.origin.x + frame.size.width / 2.0);
    let middle_y = CGFloat::from(frame.origin.y + frame.size.height / 2.0);
    CGAffineTransform {
        a: factor,
        b: 0.0,
        c: 0.0,
        d: factor,
        tx: (1.0 - factor) * (CGFloat::from(scaling.about.x) - middle_x),
        ty: (1.0 - factor) * (CGFloat::from(scaling.about.y) - middle_y),
    }
}

fn moved_into(rect: Rect, outer: Rect) -> Rect {
    Rect::new(
        Point::new(
            rect.origin.x - outer.origin.x,
            rect.origin.y - outer.origin.y,
        ),
        rect.size,
    )
}
