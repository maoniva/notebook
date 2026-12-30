use std::cell::{Cell, RefCell};

use drawing::Colour;
use geometry::{Point, Rect, Scaling};
use host_contract::{LaidPlatformView, PasteControlColours, RoundedClip, ScrollAxis};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_core_foundation::{CGAffineTransform, CGFloat, CGPoint, CGRect};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIButtonConfigurationCornerStyle, UIColor, UIEvent, UIGestureRecognizer,
    UIGestureRecognizerDelegate, UIPanGestureRecognizer, UIPasteControl,
    UIPasteControlConfiguration, UIPasteControlDisplayMode, UIResponder, UIView,
};

use super::scroll_view::{moved_rect, pan_is_across};
use super::text_input_place::TextInputPlace;
use super::text_input_view::TextInputView;

struct ShownPartIvars {
    place: TextInputPlace,
    target: Weak<TextInputView>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostPasteControlShownPart"]
    #[ivars = ShownPartIvars]
    struct ShownPart;

    impl ShownPart {
        #[unsafe(method_id(hitTest:withEvent:))]
        fn hit_test(&self, point: CGPoint, event: Option<&UIEvent>) -> Option<Retained<UIView>> {
            if self.app_takes_finger(point) {
                None
            } else {
                // SAFETY: `hitTest:withEvent:` takes a point and an optional event and returns an optional view, on
                // UIView as here, and is called with the arguments UIKit passed.
                unsafe { msg_send![super(self), hitTest: point, withEvent: event] }
            }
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
        let this = Self::alloc(mtm).set_ivars(ShownPartIvars {
            place: target.place(),
            target: Weak::from(target),
        });
        // SAFETY: `initWithFrame:` is UIView's designated initialiser, and takes a rectangle.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        // SAFETY: a gesture recognizer may be made with no target and no action.
        let pan = unsafe {
            UIPanGestureRecognizer::initWithTarget_action(
                UIPanGestureRecognizer::alloc(mtm),
                None,
                None,
            )
        };
        pan.setDelegate(Some(ProtocolObject::from_ref(&*view)));
        view.addGestureRecognizer(&pan);
        view
    }

    fn app_takes_finger(&self, point: CGPoint) -> bool {
        self.ivars().target.load().is_some_and(|target| {
            let in_target = target.convertPoint_fromView(point, Some(self));
            target.takes_finger_from_platform_view(in_target)
        })
    }
}

/// The platform's paste controls of one area, the app's or the platform sheet's, as many as its last frame laid, each
/// over a view of the app's, such as the toolbar's Paste control, so that a paste from there is the platform's own and
/// iOS does not ask the person to allow it. A tap on the part that shows of a partly clipped control is the platform's
/// paste too.
///
/// A control sits in a view for each clip around it, one inside another, each framed to its clip with its rounded
/// corners. They sit in one view framed to the part of the control that shows, so that the clips take no touch beside
/// it. That view has the control's scaling as its transform and its opacity as its alpha, so it moves and fades with
/// what the app draws around it, and while it takes no touches one goes to the view under it.
///
/// UIKit draws the control in a process of its own from colours fixed when it is made, and does not follow a dynamic
/// colour into another appearance, so new colours make a new control.
///
/// The control pastes as a finger lifts, however far it moved, so a pan is taken from it: a sideways one by the
/// toolbar's row under it, and an up-and-down one by a pan of the shown part's own, which does nothing with it. In the
/// platform sheet, where no row lies under it, the shown part's own takes both.
pub struct PasteControls {
    root: Retained<UIView>,
    target: Retained<TextInputView>,
    controls: RefCell<Vec<PasteControlView>>,
    mtm: MainThreadMarker,
}

impl PasteControls {
    /// None yet, to lie on `root`, the window's root view or the platform sheet's, over everything on it, and to paste
    /// into `target`.
    pub fn on(root: &UIView, target: &TextInputView, mtm: MainThreadMarker) -> Self {
        Self {
            root: root.retain(),
            target: target.retain(),
            controls: RefCell::new(Vec::new()),
            mtm,
        }
    }

    /// Lays a control for each of `laid`, from back to front, in the root view's coordinates, and hides the others.
    pub fn place(&self, laid: &[LaidPlatformView]) {
        let mut controls = self.controls.borrow_mut();
        let laid: Vec<_> = (laid.iter())
            .filter_map(|laid| Some((laid, laid.paste_control()?)))
            .collect();
        while controls.len() < laid.len() {
            controls.push(PasteControlView::on(&self.root, &self.target, self.mtm));
        }
        for (number, control) in controls.iter().enumerate() {
            control.place(laid.get(number).copied());
        }
    }
}

struct PasteControlView {
    shown_part: Retained<ShownPart>,
    clips: RefCell<Vec<Retained<UIView>>>,
    control: RefCell<Retained<UIPasteControl>>,
    colours: Cell<PasteControlColours>,
    target: Retained<TextInputView>,
    mtm: MainThreadMarker,
}

impl PasteControlView {
    fn on(root: &UIView, target: &TextInputView, mtm: MainThreadMarker) -> Self {
        let shown_part = ShownPart::new(mtm, target);
        clip_and_clear(&shown_part);
        shown_part.setHidden(true);
        let colours = PasteControlColours {
            ink: Colour::BLACK,
            fill: Colour::WHITE,
        };
        let control = paste_control(colours, target, mtm);
        shown_part.addSubview(&control);
        root.addSubview(&shown_part);
        Self {
            shown_part,
            clips: RefCell::new(Vec::new()),
            control: RefCell::new(control),
            colours: Cell::new(colours),
            target: target.retain(),
            mtm,
        }
    }

    fn place(&self, laid: Option<(&LaidPlatformView, PasteControlColours)>) {
        let Some((laid, colours, shown)) =
            laid.and_then(|(laid, colours)| Some((laid, colours, laid.place.shown()?)))
        else {
            self.shown_part.setHidden(true);
            return;
        };
        self.colour(colours);
        self.nest_in(laid.place.clips.len());
        self.shown_part.setTransform(IDENTITY);
        set_frame(&self.shown_part, shown);
        let innermost = self.frame_clips(&laid.place.clips, shown);
        set_frame(
            &self.control.borrow(),
            moved_into(laid.place.rect, innermost),
        );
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
        control.removeFromSuperview();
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
        around.addSubview(&control);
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

    fn colour(&self, colours: PasteControlColours) {
        if self.colours.replace(colours) == colours {
            return;
        }
        let replacement = paste_control(colours, &self.target, self.mtm);
        let mut control = self.control.borrow_mut();
        replacement.setFrame(control.frame());
        control.removeFromSuperview();
        let clips = self.clips.borrow();
        let around: &UIView = clips.last().map_or(&*self.shown_part, |clip| &**clip);
        around.addSubview(&replacement);
        *control = replacement;
    }
}

fn paste_control(
    PasteControlColours { ink, fill }: PasteControlColours,
    target: &TextInputView,
    mtm: MainThreadMarker,
) -> Retained<UIPasteControl> {
    let configuration = UIPasteControlConfiguration::new(mtm);
    configuration.setDisplayMode(UIPasteControlDisplayMode::LabelOnly);
    configuration.setCornerStyle(UIButtonConfigurationCornerStyle::Capsule);
    configuration.setBaseForegroundColor(Some(&ui_colour(ink)));
    configuration.setBaseBackgroundColor(Some(&ui_colour(fill)));
    let control = UIPasteControl::initWithConfiguration(UIPasteControl::alloc(mtm), &configuration);
    control.setTarget(Some(ProtocolObject::from_ref(target)));
    control
}

fn ui_colour(colour: Colour) -> Retained<UIColor> {
    let channel = |value: u8| CGFloat::from(value) / 255.0;
    UIColor::colorWithRed_green_blue_alpha(
        channel(colour.red),
        channel(colour.green),
        channel(colour.blue),
        channel(colour.alpha),
    )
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
