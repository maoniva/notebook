use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIResponder, UITextDirection, UITextGranularity, UITextInputStringTokenizer,
    UITextInputTokenizer, UITextLayoutDirection, UITextPosition, UITextRange,
    UITextStorageDirection,
};

use super::text_input_view::TextInputView;
use super::text_positions::{TextPosition, TextRange};
use crate::apple::ParagraphLines;
use host_contract::TextUnit;

/// The view whose text the tokenizer walks.
pub struct TokenizerIvars {
    view: Weak<TextInputView>,
}

define_class!(
    #[unsafe(super(UITextInputStringTokenizer, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostLineTokenizer"]
    #[ivars = TokenizerIvars]
    pub struct LineTokenizer;

    unsafe impl NSObjectProtocol for LineTokenizer {}

    unsafe impl UITextInputTokenizer for LineTokenizer {
        #[unsafe(method_id(rangeEnclosingPosition:withGranularity:inDirection:))]
        fn range_enclosing_position(
            &self,
            position: &UITextPosition,
            granularity: UITextGranularity,
            direction: UITextDirection,
        ) -> Option<Retained<UITextRange>> {
            self.range_enclosing(position, granularity, direction)
        }

        #[unsafe(method(isPosition:atBoundary:inDirection:))]
        fn is_position_at_boundary(
            &self,
            position: &UITextPosition,
            granularity: UITextGranularity,
            direction: UITextDirection,
        ) -> bool {
            self.at_boundary(position, granularity, direction)
        }

        #[unsafe(method(isPosition:withinTextUnit:inDirection:))]
        fn is_position_within_unit(
            &self,
            position: &UITextPosition,
            granularity: UITextGranularity,
            direction: UITextDirection,
        ) -> bool {
            self.within_unit(position, granularity, direction)
        }

        #[unsafe(method_id(positionFromPosition:toBoundary:inDirection:))]
        fn position_to_boundary(
            &self,
            position: &UITextPosition,
            granularity: UITextGranularity,
            direction: UITextDirection,
        ) -> Option<Retained<UITextPosition>> {
            self.to_boundary(position, granularity, direction)
        }
    }
);

impl LineTokenizer {
    pub fn new(view: &TextInputView) -> Retained<Self> {
        let this = Self::alloc(view.mtm()).set_ivars(TokenizerIvars {
            view: Weak::from(view),
        });
        let responder: &UIResponder = view.as_ref();
        // SAFETY: `initWithTextInput:` is UITextInputStringTokenizer's initialiser, and takes the responder that
        // conforms to UITextInput, which the view does. The tokenizer holds it weakly, as the view holds the
        // tokenizer.
        unsafe { msg_send![super(this), initWithTextInput: responder] }
    }

    fn walk<R>(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        walk: impl FnOnce(&ParagraphLines<'_, '_>, usize) -> R,
    ) -> Option<R> {
        if granularity != UITextGranularity::Line && granularity != UITextGranularity::Paragraph {
            return None;
        }
        let units = TextPosition::units_of(position)?;
        let unit = if granularity == UITextGranularity::Line {
            TextUnit::Line
        } else {
            TextUnit::Paragraph
        };
        let view = self.ivars().view.load()?;
        view.with_document(|document| walk(&ParagraphLines { document, unit }, units))
    }

    fn range_enclosing(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> Option<Retained<UITextRange>> {
        let mtm = self.mtm();
        self.walk(position, granularity, |lines, units| {
            lines.enclosing(units, is_forward(direction))
        })
        .map_or_else(
            // SAFETY: `rangeEnclosingPosition:withGranularity:inDirection:` takes a text position, a granularity and a
            // direction and returns an optional text range, on the superclass as here, and is called with the arguments
            // UIKit passed.
            || unsafe { msg_send![super(self), rangeEnclosingPosition: position, withGranularity: granularity, inDirection: direction] },
            |range| range.map(|range| TextRange::of(mtm, range)),
        )
    }

    fn at_boundary(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> bool {
        self.walk(position, granularity, |lines, units| {
            if is_forward(direction) {
                lines.is_end(units)
            } else {
                lines.is_start(units)
            }
        })
        .unwrap_or_else(
            // SAFETY: `isPosition:atBoundary:inDirection:` takes a text position, a granularity and a direction and
            // returns a `BOOL`, on the superclass as here, and is called with the arguments UIKit passed.
            || unsafe { msg_send![super(self), isPosition: position, atBoundary: granularity, inDirection: direction] },
        )
    }

    fn within_unit(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> bool {
        self.walk(position, granularity, |lines, units| {
            lines.is_within(units, is_forward(direction))
        })
        .unwrap_or_else(
            // SAFETY: `isPosition:withinTextUnit:inDirection:` takes a text position, a granularity and a direction and
            // returns a `BOOL`, on the superclass as here, and is called with the arguments UIKit passed.
            || unsafe { msg_send![super(self), isPosition: position, withinTextUnit: granularity, inDirection: direction] },
        )
    }

    fn to_boundary(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> Option<Retained<UITextPosition>> {
        let mtm = self.mtm();
        self.walk(position, granularity, |lines, units| {
            if is_forward(direction) {
                lines.end_after(units)
            } else {
                lines.start_before(units)
            }
        })
        .map_or_else(
            // SAFETY: `positionFromPosition:toBoundary:inDirection:` takes a text position, a granularity and a
            // direction and returns an optional text position, on the superclass as here, and is called with the
            // arguments UIKit passed.
            || unsafe { msg_send![super(self), positionFromPosition: position, toBoundary: granularity, inDirection: direction] },
            |units| units.map(|units| TextPosition::at(mtm, units)),
        )
    }
}

const fn is_forward(direction: UITextDirection) -> bool {
    direction == UITextStorageDirection::Forward.0
        || direction == UITextLayoutDirection::Right.0
        || direction == UITextLayoutDirection::Down.0
}
