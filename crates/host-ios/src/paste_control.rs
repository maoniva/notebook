use std::cell::{Cell, RefCell};

use drawing::Colour;
use geometry::{Point, Rect, Scaling};
use host_contract::{ClippedPlace, PlatformPasteControl, ScrollAxis};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_core_foundation::{CGAffineTransform, CGFloat, CGPoint, CGRect};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIButtonConfigurationCornerStyle, UIColor, UIGestureRecognizer, UIGestureRecognizerDelegate,
    UIPanGestureRecognizer, UIPasteControl, UIPasteControlConfiguration, UIPasteControlDisplayMode,
    UIResponder, UIView,
};

use super::scroll_view::{moved_rect, pan_is_across};
use super::text_input_place::TextInputPlace;
use super::text_input_view::TextInputView;

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostPasteControlShownPart"]
    #[ivars = TextInputPlace]
    struct ShownPart;

    unsafe impl NSObjectProtocol for ShownPart {}

    unsafe impl UIGestureRecognizerDelegate for ShownPart {
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            *self.ivars() == TextInputPlace::SheetArea
                || pan_is_across(recognizer, self, ScrollAxis::Horizontal)
        }
    }
);

impl ShownPart {
    fn new(mtm: MainThreadMarker, place: TextInputPlace) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(place);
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
}

/// UIKit's own paste control, laid over the toolbar's Paste control, or in the platform sheet, where the app's frame
/// names it, so that a paste from there is the platform's own and iOS does not ask the person to allow it.
///
/// The control sits in a view framed to the frame's clip, with its rounded corners, which clips it as the toolbar
/// clips its own controls, so that a control scrolled partly out of the bar shows its part inside. That view sits in
/// one framed to the part of the control that shows, so that the clip takes no touch beside the control.
///
/// The control pastes as a finger lifts, however far it moved, so a pan is taken from it: a sideways one by the
/// toolbar's row under it, and an up-and-down one by a pan of the shown part's own, which does nothing with it. In the
/// platform sheet, where no row lies under it, the shown part's own takes both.
pub struct PasteControlView {
    shown_part: Retained<ShownPart>,
    clip: Retained<UIView>,
    control: RefCell<Retained<UIPasteControl>>,
    colours: Cell<(Colour, Colour)>,
    target: Retained<TextInputView>,
    mtm: MainThreadMarker,
}

impl PasteControlView {
    /// A paste control on `root`, the window's root view or the platform sheet's, over everything on it, hidden until a
    /// frame names its place, that pastes into `target`. It shows the word Paste in a capsule, black on
    /// white until a frame names its colours.
    pub fn on(root: &UIView, target: &TextInputView, mtm: MainThreadMarker) -> Self {
        let shown_part = ShownPart::new(mtm, target.place());
        clip_and_clear(&shown_part);
        shown_part.setHidden(true);
        let clip = UIView::new(mtm);
        clip_and_clear(&clip);
        let colours = (Colour::BLACK, Colour::WHITE);
        let control = paste_control(colours, target, mtm);
        clip.addSubview(&control);
        shown_part.addSubview(&clip);
        root.addSubview(&shown_part);
        Self {
            shown_part,
            clip,
            control: RefCell::new(control),
            colours: Cell::new(colours),
            target: target.retain(),
            mtm,
        }
    }

    /// Lays the control over the place `laid` names, in the root view's coordinates, in its
    /// colours, at its opacity and scaled as it says, taking touches only when it takes presses, or hides it when
    /// none of it would show.
    ///
    /// Its scaling is the whole view's transform, so it grows and shrinks with the toolbar drawn under it: the view is
    /// framed at its whole size first, with no transform, and then scaled about the point the frame names.
    ///
    /// Its opacity is the whole view's alpha, so it fades with the toolbar drawn under it. A view that takes no touches
    /// passes a touch on to the view under it, as a press on the fading toolbar goes where it would without it.
    ///
    /// UIKit draws the control in a process of its own from colours fixed when it is made, and does not follow a
    /// dynamic colour into another appearance, so new colours make a new control. A tap on the part that shows of a
    /// partly clipped control is the platform's paste as on a whole one, without iOS asking the person.
    pub fn place(&self, laid: Option<PlatformPasteControl>) {
        let Some((laid, shown)) =
            laid.and_then(|laid| Some((laid, laid.place.clip.overlap(laid.place.rect)?)))
        else {
            self.shown_part.setHidden(true);
            return;
        };
        self.colour(laid.ink, laid.fill);
        let ClippedPlace {
            rect,
            clip,
            clip_corner_radius,
        } = laid.place;
        self.shown_part.setTransform(IDENTITY);
        set_frame(&self.shown_part, shown);
        set_frame(&self.clip, moved_into(clip, shown));
        self.clip
            .layer()
            .setCornerRadius(CGFloat::from(clip_corner_radius));
        set_frame(&self.control.borrow(), moved_into(rect, clip));
        self.shown_part
            .setTransform(view_transform_scaling_about(laid.scaling, shown));
        self.shown_part
            .setAlpha(CGFloat::from(laid.opacity) / CGFloat::from(u8::MAX));
        self.shown_part
            .setUserInteractionEnabled(laid.takes_presses);
        self.shown_part.setHidden(false);
    }

    fn colour(&self, ink: Colour, fill: Colour) {
        if self.colours.get() == (ink, fill) {
            return;
        }
        self.colours.set((ink, fill));
        let replacement = paste_control((ink, fill), &self.target, self.mtm);
        let mut control = self.control.borrow_mut();
        replacement.setFrame(control.frame());
        control.removeFromSuperview();
        self.clip.addSubview(&replacement);
        *control = replacement;
    }
}

fn paste_control(
    (ink, fill): (Colour, Colour),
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
