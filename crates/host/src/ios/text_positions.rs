use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSObject, NSString};
use objc2_ui_kit::{NSWritingDirection, UITextPosition, UITextRange, UITextSelectionRect};

use crate::apple::Utf16Range;

/// A place in the input text that UIKit holds, in UTF-16 code units from its start.
pub struct PositionIvars {
    units: usize,
}

define_class!(
    #[unsafe(super(UITextPosition, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTextPosition"]
    #[ivars = PositionIvars]
    pub struct TextPosition;

    impl TextPosition {
        #[unsafe(method(isEqual:))]
        fn is_equal(&self, other: Option<&AnyObject>) -> bool {
            other
                .and_then(|other| other.downcast_ref::<Self>())
                .is_some_and(|other| other.units() == self.units())
        }

        #[unsafe(method(hash))]
        fn hash_value(&self) -> usize {
            self.units()
        }

        #[unsafe(method_id(description))]
        fn describe(&self) -> Retained<NSString> {
            NSString::from_str(&self.units().to_string())
        }
    }
);

impl TextPosition {
    pub fn new(mtm: MainThreadMarker, units: usize) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PositionIvars { units });
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    pub fn at(mtm: MainThreadMarker, units: usize) -> Retained<UITextPosition> {
        Retained::into_super(Self::new(mtm, units))
    }

    pub fn units(&self) -> usize {
        self.ivars().units
    }

    pub fn units_of(position: &UITextPosition) -> Option<usize> {
        position.downcast_ref::<Self>().map(Self::units)
    }
}

/// A stretch of the input text that UIKit holds, from its first position to its last.
pub struct RangeIvars {
    start: Retained<TextPosition>,
    end: Retained<TextPosition>,
}

define_class!(
    #[unsafe(super(UITextRange, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTextRange"]
    #[ivars = RangeIvars]
    pub struct TextRange;

    impl TextRange {
        #[unsafe(method_id(start))]
        fn start_position(&self) -> Retained<UITextPosition> {
            Retained::into_super(self.ivars().start.clone())
        }

        #[unsafe(method_id(end))]
        fn end_position(&self) -> Retained<UITextPosition> {
            Retained::into_super(self.ivars().end.clone())
        }

        #[unsafe(method(isEmpty))]
        fn empty(&self) -> bool {
            self.units().is_empty()
        }

        #[unsafe(method(isEqual:))]
        fn is_equal(&self, other: Option<&AnyObject>) -> bool {
            other
                .and_then(|other| other.downcast_ref::<Self>())
                .is_some_and(|other| other.units() == self.units())
        }

        #[unsafe(method(hash))]
        fn hash_value(&self) -> usize {
            let units = self.units();
            units.start.wrapping_mul(31).wrapping_add(units.end)
        }

        #[unsafe(method_id(description))]
        fn describe(&self) -> Retained<NSString> {
            let units = self.units();
            NSString::from_str(&format!("{}..{}", units.start, units.end))
        }
    }
);

impl TextRange {
    pub fn new(mtm: MainThreadMarker, units: Utf16Range) -> Retained<Self> {
        let start = units.start.min(units.end);
        let end = units.start.max(units.end);
        let this = Self::alloc(mtm).set_ivars(RangeIvars {
            start: TextPosition::new(mtm, start),
            end: TextPosition::new(mtm, end),
        });
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        unsafe { msg_send![super(this), init] }
    }

    pub fn of(mtm: MainThreadMarker, units: Utf16Range) -> Retained<UITextRange> {
        Retained::into_super(Self::new(mtm, units))
    }

    pub fn units(&self) -> Utf16Range {
        Utf16Range {
            start: self.ivars().start.units(),
            end: self.ivars().end.units(),
        }
    }

    pub fn units_of(range: &UITextRange) -> Option<Utf16Range> {
        range.downcast_ref::<Self>().map(Self::units)
    }
}

/// One rectangle of a selection that UIKit draws, in the text input view's coordinates.
pub struct SelectionRectIvars {
    pub rect: CGRect,
    pub contains_start: bool,
    pub contains_end: bool,
}

define_class!(
    #[unsafe(super(UITextSelectionRect, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTextSelectionRect"]
    #[ivars = SelectionRectIvars]
    pub struct TextSelectionRect;

    impl TextSelectionRect {
        #[unsafe(method(rect))]
        fn rect(&self) -> CGRect {
            self.ivars().rect
        }

        #[unsafe(method(writingDirection))]
        fn writing_direction(&self) -> NSWritingDirection {
            NSWritingDirection::LeftToRight
        }

        #[unsafe(method(containsStart))]
        fn contains_start(&self) -> bool {
            self.ivars().contains_start
        }

        #[unsafe(method(containsEnd))]
        fn contains_end(&self) -> bool {
            self.ivars().contains_end
        }

        #[unsafe(method(isVertical))]
        fn is_vertical(&self) -> bool {
            false
        }
    }
);

impl TextSelectionRect {
    pub fn of(mtm: MainThreadMarker, ivars: SelectionRectIvars) -> Retained<UITextSelectionRect> {
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
        Retained::into_super(unsafe { msg_send![super(this), init] })
    }
}
