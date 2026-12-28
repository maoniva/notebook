use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSNumber, NSString, NSValue};
use objc2_quartz_core::{
    CABasicAnimation, CAMediaTiming, CAMediaTimingFunction, kCAMediaTimingFunctionEaseOut,
};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions, UIColor, UITextSelectionDisplayInteraction, UIView,
};

use super::TextInputView;
use crate::floating_caret::{
    CaretBox, FloatingCaret, GHOST_CARET_FADE_SECONDS, TEXT_CARET_LAYER_NAME, TextCaretLook,
    TextShown,
};
use crate::scroll_view::HostScrollView;
use crate::text_input_place::TextInputPlace;
use crate::text_positions::TextPosition;

const FLOATING_CARET_SETTLE_SECONDS: f64 = 0.06;

const FADED_TEXT_CARET_ALPHA: f64 = 0.01;

const GHOST_CARET_OPACITY: f64 = 0.3;

/// What the text input view keeps while the keyboard's space bar floats the caret.
#[derive(Default)]
pub struct FloatingCaretState {
    caret: RefCell<FloatingCaret>,
    view: RefCell<Option<Retained<UIView>>>,
    text_caret_view: RefCell<Option<Retained<UIView>>>,
    text_caret_look: Cell<Option<TextCaretLook>>,
}

impl FloatingCaretState {
    /// Whether the keyboard floats the caret now.
    pub fn is_floating(&self) -> bool {
        self.caret.borrow().is_floating()
    }
}

impl TextInputView {
    /// The keyboard's space bar was held, and the caret floats from `point`.
    pub fn begin_floating_caret(&self, point: CGPoint) {
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .begin(point.x, point.y);
        let view = self
            .ivars()
            .floating
            .view
            .borrow_mut()
            .get_or_insert_with(|| {
                let view = platform_caret_view_or_plain(self);
                self.addSubview(&view);
                view
            })
            .clone();
        view.layer().removeAllAnimations();
        view.layer().setOpacity(1.0);
        self.tell_app_of_caret_float(true);
        self.show_floating_caret();
        self.follow_handle_drag();
    }

    /// The finger on the space bar moved, and the floating caret with it.
    pub fn move_floating_caret(&self, point: CGPoint) {
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .move_to(point.x, point.y);
        self.show_floating_caret();
        self.follow_handle_drag();
    }

    /// The finger lifted from the space bar: the floating caret settles onto the caret in the text and goes, and the
    /// caret in the text shows as usual again.
    pub fn end_floating_caret(&self) {
        let text_caret = self.text_caret_box();
        self.ivars().floating.caret.borrow_mut().end();
        if let Some(view) = self.ivars().floating.view.borrow().as_ref() {
            settle_onto_text_caret(view, text_caret);
        }
        self.look_text_caret(TextCaretLook::Usual, None);
        self.follow_handle_drag();
        self.tell_app_of_caret_float(false);
    }

    fn tell_app_of_caret_float(&self, started: bool) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("keyboard caret float", &format!("started={started}"));
            scroll_view.with_host(|host, now| host.send_keyboard_caret_float(started, now));
        }
    }

    /// Puts the floating caret where the keyboard's point is, and shows the caret in the text faded or as a ghost,
    /// as the selection the keyboard set now places it.
    pub fn show_floating_caret(&self) {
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
        self.look_text_caret(look, Some(text_caret));
    }

    /// The middle of the floating caret in the window, while the keyboard floats it.
    pub fn floating_caret_middle_in_window(&self) -> Option<CGPoint> {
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

    /// Where a hit test the keyboard asks for at `point` lands while the caret floats: inside the text shown, or on
    /// the caret in the text, left where an edge scroll put it.
    pub fn keyboard_point_in_text(&self, point: CGPoint) -> CGPoint {
        let floating = &self.ivars().floating;
        let (Some(text_caret), Some(shown), true) = (
            self.text_caret_box(),
            self.text_shown(),
            floating.is_floating(),
        ) else {
            return point;
        };
        floating
            .caret
            .borrow()
            .in_text_shown((point.x, point.y), text_caret.height, shown)
            .map_or_else(
                || {
                    CGPoint::new(
                        text_caret.x + text_caret.width / 2.0,
                        text_caret.y + text_caret.height / 2.0,
                    )
                },
                |(x, y)| CGPoint::new(x, y),
            )
    }

    /// The text scrolled by `scrolled` points with the floating caret held at an edge: the floating caret scrolls with
    /// it, and the caret in the text follows on the line at that edge, as the keyboard sends no point while the
    /// finger rests.
    pub fn follow_scroll_with_floating_caret(&self, scrolled: f64) {
        if scrolled.abs() < f64::EPSILON {
            return;
        }
        self.ivars()
            .floating
            .caret
            .borrow_mut()
            .text_scrolled(scrolled);
        let (Some(text_caret), Some(shown)) = (self.text_caret_box(), self.text_shown()) else {
            return;
        };
        let aim = self
            .ivars()
            .floating
            .caret
            .borrow()
            .text_caret_aim(text_caret, shown, scrolled);
        let units = aim.and_then(|(x, y)| {
            self.closest(CGPoint::new(x, y), None)
                .and_then(|position| TextPosition::units_of(&position))
        });
        if let Some(units) = units {
            let caret = host_apple::Utf16Range {
                start: units,
                end: units,
            };
            if self.with_document(|document| document.selected_range()) != Some(caret) {
                self.select_and_tell(caret);
            }
        }
        self.show_floating_caret();
    }

    fn text_shown(&self) -> Option<TextShown> {
        let scroll_view = self.ivars().scroll_view.load()?;
        if self.place() == TextInputPlace::SheetArea {
            return Some(self.text_shown_in_sheet(&scroll_view));
        }
        let seen = scroll_view.seen_span();
        let offset = scroll_view.contentOffset().y;
        Some(TextShown {
            top: offset + seen.top,
            bottom: offset + seen.bottom,
        })
    }

    fn text_shown_in_sheet(&self, scroll_view: &HostScrollView) -> TextShown {
        scroll_view
            .text_scrolling(TextInputPlace::SheetArea)
            .map_or_else(
                || TextShown {
                    top: 0.0,
                    bottom: self.bounds().size.height,
                },
                |scrolling| {
                    let scroller: &UIView = &scrolling.scroll_view;
                    let scroller_top =
                        scroller.convertPoint_toView(scroller.bounds().origin, Some(self));
                    TextShown {
                        top: scroller_top.y + scrolling.seen.top,
                        bottom: scroller_top.y + scrolling.seen.bottom,
                    }
                },
            )
    }

    /// Shows the caret in the text faded or as a ghost again after UIKit laid out its selection views, which puts the
    /// caret's look back as it moves it.
    pub fn keep_floating_caret_look(&self) {
        if self.ivars().floating.is_floating() {
            self.show_floating_caret();
        }
    }

    /// Shows the platform's caret again, unless the keyboard floats the caret anew: it comes back unseen as the float
    /// ends, since UIKit draws it where it was before the float for one refresh, and shows once the floating caret has
    /// settled onto it.
    pub fn show_platform_caret(&self) {
        if self.ivars().floating.is_floating() {
            return;
        }
        for interaction in &self.interactions() {
            let object: &AnyObject = interaction.as_ref();
            if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>() {
                display.cursorView().setAlpha(1.0);
            }
        }
    }

    fn show_platform_caret_once_settled(&self) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: `showPlatformCaret:` is a method of this class that takes one ignored object argument.
        unsafe {
            let () = msg_send![
                target,
                performSelector: sel!(showPlatformCaret:),
                withObject: Option::<&AnyObject>::None,
                afterDelay: FLOATING_CARET_SETTLE_SECONDS
            ];
        }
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

    fn look_text_caret(&self, look: TextCaretLook, text_caret: Option<CaretBox>) {
        let floating = look != TextCaretLook::Usual;
        for interaction in &self.interactions() {
            let object: &AnyObject = interaction.as_ref();
            if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>()
                && display.isActivated() == floating
            {
                if !floating {
                    display.cursorView().setAlpha(0.0);
                    self.show_platform_caret_once_settled();
                }
                display.setActivated(!floating);
            }
        }
        let earlier_look = self
            .ivars()
            .floating
            .text_caret_look
            .replace(Some(look))
            .unwrap_or(TextCaretLook::Usual);
        let mut text_caret_view = self.ivars().floating.text_caret_view.borrow_mut();
        let (Some(text_caret), true) = (text_caret, floating) else {
            if let Some(view) = text_caret_view.as_ref() {
                view.setHidden(true);
            }
            return;
        };
        let view = text_caret_view.get_or_insert_with(|| {
            let view = plain_text_caret_view_in_ghost_grey(self.mtm());
            self.addSubview(&view);
            view
        });
        view.setHidden(false);
        view.setFrame(cg_rect(text_caret));
        if look.fades_in_after(earlier_look) {
            fade_in(view);
        } else if look != TextCaretLook::Ghost {
            view.layer().removeAllAnimations();
        }
        view.setAlpha(if look == TextCaretLook::Ghost {
            1.0
        } else {
            FADED_TEXT_CARET_ALPHA
        });
    }
}

fn plain_text_caret_view_in_ghost_grey(mtm: MainThreadMarker) -> Retained<UIView> {
    let view = UIView::new(mtm);
    view.setBackgroundColor(Some(
        &UIColor::labelColor().colorWithAlphaComponent(GHOST_CARET_OPACITY),
    ));
    let layer = view.layer();
    layer.setCornerRadius(1.0);
    layer.setName(Some(&NSString::from_str(TEXT_CARET_LAYER_NAME)));
    view
}

fn platform_caret_view_or_plain(text_input_view: &TextInputView) -> Retained<UIView> {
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

fn settle_onto_text_caret(view: &UIView, text_caret: Option<CaretBox>) {
    let layer = view.layer();
    layer.removeAllAnimations();
    layer.setOpacity(0.0);
    let Some(text_caret) = text_caret else {
        return;
    };
    let from = layer.position();
    view.setFrame(cg_rect(CaretBox {
        x: text_caret.x,
        y: text_caret.y,
        width: view.frame().size.width,
        height: text_caret.height,
    }));
    // SAFETY: the name is one of Core Animation's timing function names.
    let timing = CAMediaTimingFunction::functionWithName(unsafe { kCAMediaTimingFunctionEaseOut });
    let slide = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("position")));
    // SAFETY: `valueWithCGPoint:` takes any point.
    let from = unsafe { NSValue::valueWithCGPoint(from) };
    // SAFETY: an animation of `position` takes an NSValue holding a CGPoint as its `fromValue`.
    unsafe { slide.setFromValue(Some(&from)) };
    slide.setDuration(FLOATING_CARET_SETTLE_SECONDS);
    slide.setTimingFunction(Some(&timing));
    layer.addAnimation_forKey(&slide, Some(&NSString::from_str("settle")));
    let shown_until_settled =
        CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("opacity")));
    let opaque = NSNumber::new_f32(1.0);
    // SAFETY: an animation of `opacity` takes an NSNumber as its `fromValue` and `toValue`.
    unsafe { shown_until_settled.setFromValue(Some(&opaque)) };
    // SAFETY: as above.
    unsafe { shown_until_settled.setToValue(Some(&opaque)) };
    shown_until_settled.setDuration(FLOATING_CARET_SETTLE_SECONDS);
    layer.addAnimation_forKey(
        &shown_until_settled,
        Some(&NSString::from_str("shown until settled")),
    );
}

fn fade_in(view: &UIView) {
    let fade = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("opacity")));
    let faded = NSNumber::new_f64(FADED_TEXT_CARET_ALPHA);
    // SAFETY: an animation of `opacity` takes an NSNumber as its `fromValue`.
    unsafe { fade.setFromValue(Some(&faded)) };
    fade.setDuration(GHOST_CARET_FADE_SECONDS);
    view.layer()
        .addAnimation_forKey(&fade, Some(&NSString::from_str("ghost fade")));
}

const fn cg_rect(caret_box: CaretBox) -> CGRect {
    CGRect::new(
        CGPoint::new(caret_box.x, caret_box.y),
        CGSize::new(caret_box.width, caret_box.height),
    )
}
