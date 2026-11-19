use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol};
use objc2_ui_kit::{
    UIResponder, UITextDirection, UITextInputTokenizer, UITextGranularity, UITextInputStringTokenizer, UITextLayoutDirection,
    UITextPosition, UITextRange, UITextStorageDirection,
};

use crate::content_view::EditorContentView;
use crate::core::Core;
use crate::positions::{TextPosition, TextRange};
use nb_core::ffi_text::NbCaret;

pub struct TokenizerIvars {
    view: Weak<EditorContentView>,
}

define_class!(
    #[unsafe(super(UITextInputStringTokenizer, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBLineTokenizer"]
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
        fn is_position_at_boundary(&self, position: &UITextPosition, granularity: UITextGranularity, direction: UITextDirection) -> bool {
            self.at_boundary(position, granularity, direction)
        }

        #[unsafe(method(isPosition:withinTextUnit:inDirection:))]
        fn is_position_within_unit(&self, position: &UITextPosition, granularity: UITextGranularity, direction: UITextDirection) -> bool {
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

fn forward(direction: UITextDirection) -> bool {
    direction == UITextStorageDirection::Forward.0
        || direction == UITextLayoutDirection::Right.0
        || direction == UITextLayoutDirection::Down.0
}

impl LineTokenizer {
    fn range_enclosing(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> Option<Retained<UITextRange>> {
        if granularity == UITextGranularity::Line
            && let (Some(core), Some(caret)) = (self.core(), TextPosition::of(position))
        {
            return self.enclosing_line(core, caret, forward(direction)).map(Retained::into_super);
        }
        unsafe {
            msg_send![super(self), rangeEnclosingPosition: position, withGranularity: granularity, inDirection: direction]
        }
    }

    fn at_boundary(&self, position: &UITextPosition, granularity: UITextGranularity, direction: UITextDirection) -> bool {
        if granularity == UITextGranularity::Line
            && let (Some(core), Some(caret)) = (self.core(), TextPosition::of(position))
        {
            let line = core.line_bounds(caret.caret());
            return if forward(direction) { caret.offset() == line.end } else { caret.offset() == line.start };
        }
        unsafe { msg_send![super(self), isPosition: position, atBoundary: granularity, inDirection: direction] }
    }

    fn within_unit(&self, position: &UITextPosition, granularity: UITextGranularity, direction: UITextDirection) -> bool {
        if granularity == UITextGranularity::Line
            && let (Some(core), Some(caret)) = (self.core(), TextPosition::of(position))
        {
            if !caret.upstream() {
                return self.enclosing_line(core, caret, forward(direction)).is_some();
            }
            let line = core.line_bounds(caret.caret());
            return if forward(direction) { caret.offset() < line.end } else { caret.offset() > line.start };
        }
        unsafe { msg_send![super(self), isPosition: position, withinTextUnit: granularity, inDirection: direction] }
    }

    fn to_boundary(
        &self,
        position: &UITextPosition,
        granularity: UITextGranularity,
        direction: UITextDirection,
    ) -> Option<Retained<UITextPosition>> {
        if let (Some(core), Some(caret)) = (self.core(), TextPosition::of(position)) {
            if granularity == UITextGranularity::Paragraph {
                return Some(Retained::into_super(self.paragraph_boundary(core, caret.offset(), forward(direction))));
            }
            if granularity == UITextGranularity::Line {
                return self.line_boundary(core, caret, forward(direction)).map(Retained::into_super);
            }
        }
        unsafe { msg_send![super(self), positionFromPosition: position, toBoundary: granularity, inDirection: direction] }
    }

    pub fn new(view: &EditorContentView) -> Retained<Self> {
        let this = Self::alloc(view.mtm()).set_ivars(TokenizerIvars { view: Weak::from(view) });
        let responder: &UIResponder = view.as_ref();
        unsafe { msg_send![super(this), initWithTextInput: responder] }
    }

    fn core(&self) -> Option<Core> {
        self.ivars().view.load()?.core()
    }

    fn position(&self, offset: usize, upstream: bool) -> Retained<TextPosition> {
        TextPosition::new(self.mtm(), offset, upstream)
    }

    fn line_range(&self, start: usize, end: usize) -> Retained<TextRange> {
        TextRange::new(self.mtm(), self.position(start, false), self.position(end, true))
    }

    fn enclosing_line(&self, core: Core, position: &TextPosition, forward: bool) -> Option<Retained<TextRange>> {
        let offset = position.offset();
        if !position.upstream() {
            let line = core.line_bounds(NbCaret { offset, upstream: false });
            let encloses = line.start < line.end && line.start <= offset && offset <= line.end;
            return encloses.then(|| self.line_range(line.start, line.end));
        }
        let line = core.line_bounds(NbCaret { offset, upstream: !forward });
        let encloses = if forward { line.end > offset } else { line.start < offset };
        encloses.then(|| self.line_range(line.start, line.end))
    }

    fn paragraph_boundary(&self, core: Core, offset: usize, forward: bool) -> Retained<TextPosition> {
        let paragraph = core.paragraph_of(offset);
        if !forward {
            return self.position(core.paragraph_start(paragraph), false);
        }
        let next = if paragraph + 1 < core.paragraph_count() {
            core.paragraph_start(paragraph + 1) - 1
        } else {
            core.length()
        };
        self.position(next, false)
    }

    fn line_boundary(&self, core: Core, position: &TextPosition, forward: bool) -> Option<Retained<TextPosition>> {
        let offset = position.offset();
        let line = core.line_bounds(position.caret());
        if forward {
            if offset < line.end {
                return Some(self.position(line.end, true));
            }
            if offset >= core.length() {
                return None;
            }
            let next = core.line_bounds(NbCaret { offset, upstream: false });
            let following = if next.end > offset { next } else { core.line_bounds(NbCaret { offset: offset + 1, upstream: false }) };
            return (following.end > offset).then(|| self.position(following.end, true));
        }
        if offset > line.start {
            return Some(self.position(line.start, false));
        }
        if offset == 0 {
            return None;
        }
        let previous = core.line_bounds(NbCaret { offset, upstream: true });
        let preceding = if previous.start < offset { previous } else { core.line_bounds(NbCaret { offset: offset - 1, upstream: true }) };
        (preceding.start < offset).then(|| self.position(preceding.start, false))
    }
}
