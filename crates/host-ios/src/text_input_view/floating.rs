use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{DefinedClass, MainThreadOnly, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSString, NSValue};
use objc2_quartz_core::{
    CABasicAnimation, CAMediaTiming, CAMediaTimingFunction, kCAMediaTimingFunctionEaseOut,
};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions, UIColor, UITextSelectionDisplayInteraction, UIView,
};

use super::TextInputView;
use crate::floating_caret::{CaretBox, FloatingCaret, TextCaretLook};
use crate::text_positions::TextPosition;

/// How long the floating caret takes to settle onto the caret in the text when the finger lifts. `UITextView`'s was
/// not measured (`docs/not-yet.md`).
const FLOATING_CARET_SETTLE_SECONDS: f64 = 0.15;

/// The alpha `UITextView` gives the caret in the text while the floating caret is near it
/// (`docs/research/ios-space-bar-caret.md`).
const FADED_TEXT_CARET_ALPHA: f64 = 0.01;

/// What the text input view keeps while the keyboard's space bar floats the caret.
#[derive(Default)]
pub struct FloatingCaretState {
    caret: RefCell<FloatingCaret>,
    view: RefCell<Option<Retained<UIView>>>,
}

impl FloatingCaretState {
    /// Whether the keyboard floats the caret now.
    pub fn is_floating(&self) -> bool {
        self.caret.borrow().is_floating()
    }
}

impl TextInputView {
    /// The keyboard's space bar was held, and the caret floats from `point`.
    pub(super) fn begin_floating_caret(&self, point: CGPoint) {
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .begin(point.x, point.y);
        if self.ivars().floating.view.borrow().is_none() {
            let view = floating_caret_view(self);
            self.addSubview(&view);
            self.ivars().floating.view.replace(Some(view));
        }
        self.show_floating_caret();
        self.follow_handle_drag();
    }

    /// The finger on the space bar moved, and the floating caret with it.
    pub(super) fn move_floating_caret(&self, point: CGPoint) {
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .move_to(point.x, point.y);
        self.show_floating_caret();
    }

    /// The finger lifted from the space bar: the floating caret settles onto the caret in the text, which shows as
    /// usual again.
    pub(super) fn end_floating_caret(&self) {
        let Some(text_caret) = self.text_caret_box() else {
            self.ivars().floating.caret.borrow_mut().end();
            self.remove_floating_caret();
            self.follow_handle_drag();
            return;
        };
        if let Some(view) = self.ivars().floating.view.borrow().as_ref() {
            settle(view, text_caret);
        }
        self.ivars().floating.caret.borrow_mut().end();
        self.follow_handle_drag();
        let target: &AnyObject = self.as_ref();
        // SAFETY: `removeFloatingCaret` is a method of this class that takes one ignored object argument.
        unsafe {
            let () = msg_send![
                target,
                performSelector: sel!(removeFloatingCaret:),
                withObject: Option::<&AnyObject>::None,
                afterDelay: FLOATING_CARET_SETTLE_SECONDS
            ];
        }
    }

    /// Removes the floating caret once it has settled, unless the keyboard floats it again.
    pub(super) fn remove_floating_caret(&self) {
        if self.ivars().floating.is_floating() {
            return;
        }
        if let Some(view) = self.ivars().floating.view.take() {
            view.removeFromSuperview();
        }
        self.look_text_caret(TextCaretLook::Usual);
    }

    /// Puts the floating caret where the keyboard's point is, and shows the caret in the text faded or as a ghost,
    /// as the selection the keyboard set now places it.
    pub(super) fn show_floating_caret(&self) {
        let Some(text_caret) = self.text_caret_box() else {
            return;
        };
        let (floating_box, look) = {
            let caret = self.ivars().floating.caret.borrow();
            (
                caret.floating_box(text_caret),
                caret.text_caret_look(text_caret),
            )
        };
        if let (Some(floating_box), Some(view)) =
            (floating_box, self.ivars().floating.view.borrow().as_ref())
        {
            view.layer().removeAllAnimations();
            view.setFrame(cg_rect(floating_box));
        }
        self.look_text_caret(look);
    }

    /// The middle of the floating caret in the window, while the keyboard floats it.
    pub(super) fn floating_caret_middle_in_window(&self) -> Option<CGPoint> {
        let text_caret = self.text_caret_box()?;
        let floating = self
            .ivars()
            .floating
            .caret
            .borrow()
            .floating_box(text_caret)?;
        let middle = CGPoint::new(
            floating.x + floating.width / 2.0,
            floating.y + floating.height / 2.0,
        );
        Some(self.convertPoint_toView(middle, None))
    }

    /// Where a point the keyboard gives lies in the text, after the text scrolled under the floating caret.
    pub(super) fn keyboard_point_in_text(&self, point: CGPoint) -> CGPoint {
        let (x, y) = self
            .ivars()
            .floating
            .caret
            .borrow()
            .in_text(point.x, point.y);
        CGPoint::new(x, y)
    }

    /// The text scrolled by `scrolled` points under the floating caret, held at an edge: the floating caret keeps its
    /// place on screen, and the caret in the text follows it, as the keyboard sends no point while the finger rests.
    pub(super) fn follow_scroll_with_floating_caret(&self, scrolled: f64) {
        if scrolled.abs() < f64::EPSILON {
            return;
        }
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .text_scrolled(scrolled);
        let Some(text_caret) = self.text_caret_box() else {
            return;
        };
        let floating = self
            .ivars()
            .floating
            .caret
            .borrow()
            .floating_box(text_caret);
        if let Some(floating) = floating {
            let middle = CGPoint::new(
                floating.x + floating.width / 2.0,
                floating.y + floating.height / 2.0,
            );
            if let Some(units) = self
                .closest(middle, None)
                .and_then(|position| TextPosition::units_of(&position))
            {
                let caret = host_apple::Utf16Range {
                    start: units,
                    end: units,
                };
                if self.with_document(|document| document.selected_range()) != Some(caret) {
                    self.select_and_tell(caret);
                }
            }
        }
        self.show_floating_caret();
    }

    fn text_caret_box(&self) -> Option<CaretBox> {
        let range = self.with_document(|document| document.selected_range())?;
        let rect = self.caret_rect(&TextPosition::at(self.mtm(), range.end));
        Some(CaretBox {
            x: rect.origin.x,
            y: rect.origin.y,
            width: rect.size.width,
            height: rect.size.height,
        })
    }

    fn look_text_caret(&self, look: TextCaretLook) {
        for interaction in &self.interactions() {
            let object: &AnyObject = interaction.as_ref();
            if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>() {
                let cursor = display.cursorView();
                let (alpha, tint, blinking) = match look {
                    TextCaretLook::Usual => (1.0, None, true),
                    TextCaretLook::Faded => (FADED_TEXT_CARET_ALPHA, None, false),
                    TextCaretLook::Ghost => (1.0, Some(UIColor::systemGrayColor()), false),
                };
                cursor.setAlpha(alpha);
                // SAFETY: a view takes any colour or none as its tint colour.
                unsafe { cursor.setTintColor(tint.as_deref()) };
                // SAFETY: the cursor view conforms to `UITextCursorView`, whose `blinking` property takes a BOOL.
                let () = unsafe { msg_send![&*cursor, setBlinking: blinking] };
            }
        }
    }
}

/// The platform's own caret view, `UIStandardTextCursorView`, where iOS has it (from 17.4), not blinking; a plain view
/// in the tint colour before that.
fn floating_caret_view(text_input_view: &TextInputView) -> Retained<UIView> {
    let mtm = text_input_view.mtm();
    let Some(class) = AnyClass::get(c"UIStandardTextCursorView") else {
        let view = UIView::new(mtm);
        view.setBackgroundColor(text_input_view.tintColor().as_deref());
        view.layer().setCornerRadius(1.0);
        return view;
    };
    // SAFETY: `UIStandardTextCursorView` is a UIView subclass whose `new` gives a view, and it conforms to
    // `UITextCursorView`, whose `blinking` property takes a BOOL.
    let view: Retained<UIView> = unsafe { msg_send![class, new] };
    // SAFETY: as above.
    let () = unsafe { msg_send![&*view, setBlinking: false] };
    view
}

/// Moves `view` onto `text_caret`, easing out over the settling time.
fn settle(view: &UIView, text_caret: CaretBox) {
    let layer = view.layer();
    let from = layer.position();
    view.setFrame(cg_rect(CaretBox {
        x: text_caret.x,
        y: text_caret.y,
        width: view.frame().size.width,
        height: text_caret.height,
    }));
    let animation = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("position")));
    // SAFETY: `valueWithCGPoint:` takes any point.
    let from = unsafe { NSValue::valueWithCGPoint(from) };
    // SAFETY: the animation's `fromValue` takes any object, here an NSValue holding a CGPoint, as `position` needs.
    unsafe { animation.setFromValue(Some(&from)) };
    animation.setDuration(FLOATING_CARET_SETTLE_SECONDS);
    // SAFETY: the name is one of Core Animation's timing function names.
    let timing = CAMediaTimingFunction::functionWithName(unsafe { kCAMediaTimingFunctionEaseOut });
    animation.setTimingFunction(Some(&timing));
    layer.addAnimation_forKey(&animation, Some(&NSString::from_str("settle")));
}

const fn cg_rect(caret_box: CaretBox) -> CGRect {
    CGRect::new(
        CGPoint::new(caret_box.x, caret_box.y),
        CGSize::new(caret_box.width, caret_box.height),
    )
}
