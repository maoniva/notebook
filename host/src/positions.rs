use std::ops::Range;

use nb_core::ffi_text::{NbCaret, NbSelectionRect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSObject, NSString};
use objc2_ui_kit::{NSWritingDirection, UITextPosition, UITextRange, UITextSelectionRect};

use crate::core::cg_rect;

#[derive(Clone, Copy)]
pub struct PositionIvars {
    pub offset: usize,
    pub upstream: bool,
}

define_class!(
    #[unsafe(super(UITextPosition, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBTextPosition"]
    #[ivars = PositionIvars]
    pub struct TextPosition;

    impl TextPosition {
        #[unsafe(method(isEqual:))]
        fn is_equal(&self, other: Option<&AnyObject>) -> bool {
            other
                .and_then(|other| other.downcast_ref::<TextPosition>())
                .is_some_and(|other| other.offset() == self.offset())
        }

        #[unsafe(method(hash))]
        fn hash_value(&self) -> usize {
            self.offset()
        }

        #[unsafe(method_id(description))]
        fn describe(&self) -> Retained<NSString> {
            NSString::from_str(&self.label())
        }
    }
);

impl TextPosition {
    pub fn new(mtm: MainThreadMarker, offset: usize, upstream: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PositionIvars { offset, upstream });
        unsafe { msg_send![super(this), init] }
    }

    pub fn label(&self) -> String {
        let caret = if self.upstream() { "^" } else { "" };
        format!("{}{caret}", self.offset())
    }

    pub fn offset(&self) -> usize {
        self.ivars().offset
    }

    pub fn upstream(&self) -> bool {
        self.ivars().upstream
    }

    pub fn caret(&self) -> NbCaret {
        NbCaret { offset: self.offset(), upstream: self.upstream() }
    }

    pub fn of(position: &UITextPosition) -> Option<&TextPosition> {
        position.downcast_ref::<TextPosition>()
    }
}

pub struct RangeIvars {
    lower: Retained<TextPosition>,
    upper: Retained<TextPosition>,
}

define_class!(
    #[unsafe(super(UITextRange, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBTextRange"]
    #[ivars = RangeIvars]
    pub struct TextRange;

    impl TextRange {
        #[unsafe(method_id(start))]
        fn start_position(&self) -> Retained<UITextPosition> {
            Retained::into_super(self.ivars().lower.clone())
        }

        #[unsafe(method_id(end))]
        fn end_position(&self) -> Retained<UITextPosition> {
            Retained::into_super(self.ivars().upper.clone())
        }

        #[unsafe(method(isEmpty))]
        fn empty(&self) -> bool {
            self.lower().offset() == self.upper().offset()
        }

        #[unsafe(method(isEqual:))]
        fn is_equal(&self, other: Option<&AnyObject>) -> bool {
            other
                .and_then(|other| other.downcast_ref::<TextRange>())
                .is_some_and(|other| other.range() == self.range())
        }

        #[unsafe(method(hash))]
        fn hash_value(&self) -> usize {
            self.lower().offset().wrapping_mul(31).wrapping_add(self.upper().offset())
        }

        #[unsafe(method_id(description))]
        fn describe(&self) -> Retained<NSString> {
            NSString::from_str(&format!("{}..{}", self.lower().label(), self.upper().label()))
        }
    }
);

impl TextRange {
    pub fn new(mtm: MainThreadMarker, a: Retained<TextPosition>, b: Retained<TextPosition>) -> Retained<Self> {
        let (lower, upper) = if a.offset() <= b.offset() { (a, b) } else { (b, a) };
        let this = Self::alloc(mtm).set_ivars(RangeIvars { lower, upper });
        unsafe { msg_send![super(this), init] }
    }

    pub fn span(mtm: MainThreadMarker, range: Range<usize>) -> Retained<Self> {
        Self::new(mtm, TextPosition::new(mtm, range.start, false), TextPosition::new(mtm, range.end, false))
    }

    pub fn lower(&self) -> &TextPosition {
        &self.ivars().lower
    }

    pub fn upper(&self) -> &TextPosition {
        &self.ivars().upper
    }

    pub fn range(&self) -> Range<usize> {
        self.lower().offset()..self.upper().offset()
    }

    pub fn of(range: &UITextRange) -> Option<&TextRange> {
        range.downcast_ref::<TextRange>()
    }
}

define_class!(
    #[unsafe(super(UITextSelectionRect, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBTextSelectionRect"]
    #[ivars = NbSelectionRect]
    pub struct TextSelectionRect;

    impl TextSelectionRect {
        #[unsafe(method(rect))]
        fn rect(&self) -> CGRect {
            cg_rect(self.ivars().rect)
        }

        #[unsafe(method(writingDirection))]
        fn writing_direction(&self) -> NSWritingDirection {
            if self.ivars().rtl { NSWritingDirection::RightToLeft } else { NSWritingDirection::LeftToRight }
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
    pub fn new(mtm: MainThreadMarker, item: NbSelectionRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(item);
        unsafe { msg_send![super(this), init] }
    }
}
