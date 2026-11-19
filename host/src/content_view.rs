use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSObject, NSObjectProtocol,
    NSRange, NSString, NSUndoManager,
};
use objc2_ui_kit::{
    NSWritingDirection, UIColor, UIKeyInput, UIPasteboard, UIResponder, UITextInput, UITextInputDelegate,
    UITextInputTokenizer, UITextInputTraits, UITextInteraction, UITextInteractionMode, UITextLayoutDirection,
    UITextPosition, UITextRange, UITextSelectionDisplayInteraction, UITextSelectionRect, UITextStorageDirection,
    UIView,
};

use crate::controller::EditorViewController;
use crate::core::{Core, EditKind, cg_rect};
use crate::positions::{TextPosition, TextRange, TextSelectionRect};
use crate::strings::{ns_string, units};
use crate::tokenizer::LineTokenizer;

pub struct ContentIvars {
    pub core: Cell<Option<Core>>,
    pub controller: RefCell<Option<Weak<EditorViewController>>>,
    input_delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<LineTokenizer>>,
    pub history: Retained<NSUndoManager>,
    interaction: OnceCell<Retained<UITextInteraction>>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBEditorContentView"]
    #[ivars = ContentIvars]
    pub struct EditorContentView;

    impl EditorContentView {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            self.core().is_some()
        }

        #[unsafe(method_id(undoManager))]
        fn undo_manager(&self) -> Option<Retained<NSUndoManager>> {
            Some(self.ivars().history.clone())
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            let became: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            self.focus_did_change(became, true);
            became
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            let resigned: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            self.focus_did_change(resigned, false);
            resigned
        }

        #[unsafe(method(canPerformAction:withSender:))]
        fn can_perform_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            self.allows_action(action, sender)
        }

        #[unsafe(method(copy:))]
        fn copy_action(&self, _sender: Option<&AnyObject>) {
            self.copy_selection();
        }

        #[unsafe(method(cut:))]
        fn cut_action(&self, _sender: Option<&AnyObject>) {
            self.cut_selection();
        }

        #[unsafe(method(paste:))]
        fn paste_action(&self, _sender: Option<&AnyObject>) {
            self.paste_text();
        }

        #[unsafe(method(selectAll:))]
        fn select_all_action(&self, _sender: Option<&AnyObject>) {
            self.select_everything();
        }

        #[unsafe(method(toggleBoldface:))]
        fn toggle_boldface_action(&self, _sender: Option<&AnyObject>) {
            self.toggle_bold();
        }
    }

    unsafe impl NSObjectProtocol for EditorContentView {}

    unsafe impl UITextInputTraits for EditorContentView {}

    unsafe impl UIKeyInput for EditorContentView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.length() > 0
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.insert(text);
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.delete();
        }
    }

    unsafe impl UITextInput for EditorContentView {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            self.text_in(range)
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &UITextRange, text: &NSString) {
            self.replace(range, text);
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            self.selected()
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            self.set_selected(range);
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<UITextRange>> {
            self.marked()
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }

        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(&self, _style: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, text: Option<&NSString>, selected: NSRange) {
            self.set_marked(text, selected);
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.unmark();
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Retained<UITextPosition> {
            self.position(0, false)
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            self.position(self.length(), false)
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range_from_position(&self, from: &UITextPosition, to: &UITextPosition) -> Option<Retained<UITextRange>> {
            self.range_between(from, to)
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_from_position_offset(&self, position: &UITextPosition, offset: NSInteger) -> Option<Retained<UITextPosition>> {
            self.position_at_offset(position, offset)
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_from_position_direction(
            &self,
            position: &UITextPosition,
            direction: UITextLayoutDirection,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            self.position_moved(position, direction, offset)
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare_position(&self, position: &UITextPosition, other: &UITextPosition) -> NSComparisonResult {
            compare(position, other)
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_from_position(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            distance(from, to)
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate_property(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.input_delegate()
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().input_delegate.borrow_mut() = delegate.map(Weak::from);
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer_property(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            self.tokenizer()
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn position_within_range(&self, range: &UITextRange, direction: UITextLayoutDirection) -> Option<Retained<UITextPosition>> {
            farthest(range, direction)
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn character_range_by_extending(&self, position: &UITextPosition, direction: UITextLayoutDirection) -> Option<Retained<UITextRange>> {
            self.extended(position, direction)
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn base_writing_direction(&self, position: &UITextPosition, _direction: UITextStorageDirection) -> NSWritingDirection {
            self.writing_direction(position)
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_base_writing_direction(&self, _direction: NSWritingDirection, _range: &UITextRange) {}

        #[unsafe(method(firstRectForRange:))]
        fn first_rect_for_range(&self, range: &UITextRange) -> CGRect {
            self.first_rect(range)
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect_for_position(&self, position: &UITextPosition) -> CGRect {
            self.caret_rect(position)
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects_for_range(&self, range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            self.selection_rects(range)
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest_position_to_point(&self, point: CGPoint) -> Option<Retained<UITextPosition>> {
            self.closest(point, None)
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_position_within(&self, point: CGPoint, range: &UITextRange) -> Option<Retained<UITextPosition>> {
            self.closest(point, Some(range))
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range_at_point(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            self.character_range(point)
        }

        #[unsafe(method_id(textInputView))]
        fn text_input_view(&self) -> Retained<UIView> {
            Retained::into_super(self.retain())
        }

        #[unsafe(method(selectionAffinity))]
        fn selection_affinity(&self) -> UITextStorageDirection {
            self.affinity()
        }

        #[unsafe(method(setSelectionAffinity:))]
        fn set_selection_affinity(&self, _affinity: UITextStorageDirection) {}
    }
);

fn compare(position: &UITextPosition, other: &UITextPosition) -> NSComparisonResult {
    let (Some(position), Some(other)) = (TextPosition::of(position), TextPosition::of(other)) else {
        return NSComparisonResult::Same;
    };
    match position.offset().cmp(&other.offset()) {
        std::cmp::Ordering::Less => NSComparisonResult::Ascending,
        std::cmp::Ordering::Greater => NSComparisonResult::Descending,
        std::cmp::Ordering::Equal => NSComparisonResult::Same,
    }
}

fn distance(from: &UITextPosition, to: &UITextPosition) -> NSInteger {
    match (TextPosition::of(from), TextPosition::of(to)) {
        (Some(from), Some(to)) => to.offset() as isize - from.offset() as isize,
        _ => 0,
    }
}

fn farthest(range: &UITextRange, direction: UITextLayoutDirection) -> Option<Retained<UITextPosition>> {
    let range = TextRange::of(range)?;
    let position = match direction {
        UITextLayoutDirection::Left | UITextLayoutDirection::Up => range.lower(),
        _ => range.upper(),
    };
    Some(Retained::into_super(position.retain()))
}

impl EditorContentView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let history = NSUndoManager::new(mtm);
        history.setGroupsByEvent(false);
        let this = Self::alloc(mtm).set_ivars(ContentIvars {
            core: Cell::new(None),
            controller: RefCell::new(None),
            input_delegate: RefCell::new(None),
            tokenizer: OnceCell::new(),
            history,
            interaction: OnceCell::new(),
        });
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        this.setBackgroundColor(Some(&UIColor::clearColor()));
        this
    }

    pub fn core(&self) -> Option<Core> {
        self.ivars().core.get()
    }

    fn length(&self) -> usize {
        self.core().map_or(0, Core::length)
    }

    fn controller(&self) -> Option<Retained<EditorViewController>> {
        self.ivars().controller.borrow().as_ref().and_then(Weak::load)
    }

    fn input_delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars().input_delegate.borrow().as_ref().and_then(Weak::load)
    }

    fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
        let tokenizer = self.ivars().tokenizer.get_or_init(|| LineTokenizer::new(self));
        ProtocolObject::from_retained(tokenizer.clone())
    }

    fn position(&self, offset: usize, upstream: bool) -> Retained<UITextPosition> {
        Retained::into_super(TextPosition::new(self.mtm(), offset, upstream))
    }

    pub fn install_interaction(&self) {
        let mtm = self.mtm();
        self.ivars().interaction.get_or_init(|| {
            let interaction = UITextInteraction::textInteractionForMode(UITextInteractionMode::Editable, mtm);
            let responder: &UIResponder = self.as_ref();
            unsafe { interaction.setTextInput(Some(responder)) };
            self.addInteraction(ProtocolObject::from_ref(&*interaction));
            interaction
        });
    }

    fn focus_did_change(&self, changed: bool, focused: bool) {
        if !changed {
            return;
        }
        if focused {
            for interaction in self.interactions() {
                let object: &AnyObject = interaction.as_ref();
                if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>() {
                    display.setActivated(true);
                    display.setNeedsSelectionUpdate();
                }
            }
        }
        if let Some(controller) = self.controller() {
            controller.focus_changed(focused);
        }
    }

    fn allows_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
        let has_range = self.core().is_some_and(|core| !core.selected_range().is_empty());
        let has_text = self.length() > 0;
        if action == sel!(cut:) || action == sel!(copy:) {
            has_range
        } else if action == sel!(paste:) {
            unsafe { UIPasteboard::generalPasteboard().hasStrings() }
        } else if action == sel!(select:) || action == sel!(selectAll:) {
            has_text && !has_range
        } else if action == sel!(toggleBoldface:) {
            true
        } else if action == sel!(toggleItalics:) || action == sel!(toggleUnderline:) || action == sel!(delete:) {
            false
        } else {
            unsafe { msg_send![super(self), canPerformAction: action, withSender: sender] }
        }
    }

    fn copy_selection(&self) {
        let Some(core) = self.core() else { return };
        let range = core.selected_range();
        if !range.is_empty() {
            unsafe { UIPasteboard::generalPasteboard().setString(Some(&ns_string(&core.text(range)))) };
        }
    }

    fn cut_selection(&self) {
        let Some(core) = self.core() else { return };
        let range = core.selected_range();
        if !range.is_empty() {
            self.copy_selection();
            self.edit(range, &[], "Cut");
        }
    }

    fn paste_text(&self) {
        let Some(core) = self.core() else { return };
        let Some(text) = (unsafe { UIPasteboard::generalPasteboard().string() }) else { return };
        self.edit(core.selected_range(), &units(&text), "Paste");
    }

    fn select_everything(&self) {
        let Some(core) = self.core() else { return };
        self.programmatic(false, || core.select(0, core.length(), false));
    }

    fn toggle_bold(&self) {
        let Some(core) = self.core() else { return };
        let has_range = !core.selected_range().is_empty();
        let mut new_group = false;
        self.programmatic(has_range, || new_group = core.toggle_bold().new_group);
        if new_group {
            self.register_undo("Bold");
        }
    }

    fn insert(&self, text: &NSString) {
        let Some(core) = self.core() else { return };
        self.finish(core.insert(&units(text)).new_group, "Typing");
    }

    fn delete(&self) {
        let Some(core) = self.core() else { return };
        self.finish(core.delete_backward().new_group, "Typing");
    }

    fn text_in(&self, range: &UITextRange) -> Option<Retained<NSString>> {
        let core = self.core()?;
        let range = TextRange::of(range)?.range();
        let end = range.end.min(core.length());
        Some(ns_string(&core.text(range.start.min(end)..end)))
    }

    fn replace(&self, range: &UITextRange, text: &NSString) {
        let (Some(core), Some(range)) = (self.core(), TextRange::of(range)) else { return };
        self.finish(core.replace(range.range(), &units(text), EditKind::Replace).new_group, "Replace");
    }

    fn selected(&self) -> Option<Retained<UITextRange>> {
        let selection = self.core()?.selection();
        let lower = selection.anchor.min(selection.focus);
        let upper = selection.anchor.max(selection.focus);
        let mtm = self.mtm();
        let range = TextRange::new(
            mtm,
            TextPosition::new(mtm, lower, selection.upstream && lower == upper),
            TextPosition::new(mtm, upper, selection.upstream),
        );
        Some(Retained::into_super(range))
    }

    fn set_selected(&self, range: Option<&UITextRange>) {
        let (Some(core), Some(range)) = (self.core(), range.and_then(TextRange::of)) else { return };
        core.select(range.lower().offset(), range.upper().offset(), range.upper().upstream());
        if let Some(controller) = self.controller() {
            controller.selection_did_move(true);
        }
    }

    fn marked(&self) -> Option<Retained<UITextRange>> {
        let marked = self.core()?.marked()?;
        Some(Retained::into_super(TextRange::span(self.mtm(), marked)))
    }

    fn set_marked(&self, text: Option<&NSString>, selected: NSRange) {
        let Some(core) = self.core() else { return };
        let text = text.map(units).unwrap_or_default();
        let change = core.set_marked(&text, selected.location..selected.location + selected.length);
        self.finish(change.new_group, "Typing");
    }

    fn unmark(&self) {
        let Some(core) = self.core() else { return };
        core.unmark();
        if let Some(controller) = self.controller() {
            controller.text_did_edit();
        }
    }

    fn range_between(&self, from: &UITextPosition, to: &UITextPosition) -> Option<Retained<UITextRange>> {
        let (from, to) = (TextPosition::of(from)?, TextPosition::of(to)?);
        Some(Retained::into_super(TextRange::new(self.mtm(), from.retain(), to.retain())))
    }

    fn position_at_offset(&self, position: &UITextPosition, offset: NSInteger) -> Option<Retained<UITextPosition>> {
        let target = TextPosition::of(position)?.offset() as isize + offset;
        if target < 0 || target as usize > self.length() {
            return None;
        }
        Some(self.position(target as usize, false))
    }

    fn position_moved(
        &self,
        position: &UITextPosition,
        direction: UITextLayoutDirection,
        offset: NSInteger,
    ) -> Option<Retained<UITextPosition>> {
        let core = self.core()?;
        let mut caret = TextPosition::of(position)?.caret();
        let code = match direction {
            UITextLayoutDirection::Right => 0,
            UITextLayoutDirection::Left => 1,
            UITextLayoutDirection::Up => 2,
            _ => 3,
        };
        for _ in 0..offset.max(0) {
            caret = core.moved(caret, code);
        }
        Some(self.position(caret.offset, caret.upstream))
    }

    fn extended(&self, position: &UITextPosition, direction: UITextLayoutDirection) -> Option<Retained<UITextRange>> {
        let core = self.core()?;
        let position = TextPosition::of(position)?;
        let line = core.line_bounds(position.caret());
        let mtm = self.mtm();
        let (from, to) = match direction {
            UITextLayoutDirection::Left => (TextPosition::new(mtm, line.start, false), position.retain()),
            UITextLayoutDirection::Right => (position.retain(), TextPosition::new(mtm, line.end, true)),
            UITextLayoutDirection::Up => (TextPosition::new(mtm, 0, false), position.retain()),
            _ => (position.retain(), TextPosition::new(mtm, self.length(), false)),
        };
        Some(Retained::into_super(TextRange::new(mtm, from, to)))
    }

    fn writing_direction(&self, position: &UITextPosition) -> NSWritingDirection {
        match (self.core(), TextPosition::of(position)) {
            (Some(core), Some(position)) if core.is_right_to_left(position.offset()) => NSWritingDirection::RightToLeft,
            (Some(_), Some(_)) => NSWritingDirection::LeftToRight,
            _ => NSWritingDirection::Natural,
        }
    }

    fn first_rect(&self, range: &UITextRange) -> CGRect {
        let (Some(core), Some(range)) = (self.core(), TextRange::of(range)) else { return CGRect::default() };
        if range.range().is_empty() {
            return core.caret_rect(range.lower().offset(), range.lower().upstream());
        }
        core.selection_rects(range.range()).first().map(|item| cg_rect(item.rect)).unwrap_or_default()
    }

    fn caret_rect(&self, position: &UITextPosition) -> CGRect {
        match (self.core(), TextPosition::of(position)) {
            (Some(core), Some(position)) => core.caret_rect(position.offset(), position.upstream()),
            _ => CGRect::default(),
        }
    }

    fn selection_rects(&self, range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
        let (Some(core), Some(range)) = (self.core(), TextRange::of(range)) else { return NSArray::new() };
        let mtm = self.mtm();
        let rects: Vec<Retained<UITextSelectionRect>> = core
            .selection_rects(range.range())
            .into_iter()
            .map(|item| Retained::into_super(TextSelectionRect::new(mtm, item)))
            .collect();
        NSArray::from_retained_slice(&rects)
    }

    fn closest(&self, point: CGPoint, within: Option<&UITextRange>) -> Option<Retained<UITextPosition>> {
        let caret = self.core()?.closest(point);
        let Some(range) = within else {
            return Some(self.position(caret.offset, caret.upstream));
        };
        let range = TextRange::of(range)?;
        let offset = caret.offset.clamp(range.lower().offset(), range.upper().offset());
        Some(self.position(offset, offset == caret.offset && caret.upstream))
    }

    fn character_range(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
        let core = self.core()?;
        let start = core.clamp(core.closest(point).offset);
        let end = core.grapheme_after(start).min(core.length()).max(start);
        Some(Retained::into_super(TextRange::span(self.mtm(), start..end)))
    }

    fn affinity(&self) -> UITextStorageDirection {
        match self.core() {
            Some(core) if core.selection().upstream => UITextStorageDirection::Backward,
            _ => UITextStorageDirection::Forward,
        }
    }

    fn finish(&self, new_group: bool, action: &str) {
        if new_group {
            self.register_undo(action);
        }
        if let Some(controller) = self.controller() {
            controller.text_did_edit();
        }
    }

    fn edit(&self, range: Range<usize>, text: &[u16], action: &str) {
        let Some(core) = self.core() else { return };
        let mut new_group = false;
        self.programmatic(true, || new_group = core.replace(range, text, EditKind::Other).new_group);
        if new_group {
            self.register_undo(action);
        }
    }

    pub fn register_undo(&self, action: &str) {
        let history = &self.ivars().history;
        history.beginUndoGrouping();
        self.register_step(true, action);
        history.endUndoGrouping();
    }

    fn register_step(&self, undo: bool, action: &str) {
        let history = &self.ivars().history;
        let view = Weak::from(self);
        let name = action.to_owned();
        let block = RcBlock::new(move |_target: NonNull<AnyObject>| {
            if let Some(view) = view.load() {
                view.step(undo, &name);
            }
        });
        let target: &AnyObject = self.as_ref();
        unsafe { history.registerUndoWithTarget_handler(target, &block) };
        history.setActionName(&NSString::from_str(action));
    }

    fn step(&self, undo: bool, action: &str) {
        let Some(core) = self.core() else { return };
        self.programmatic(true, || if undo { core.undo() } else { core.redo() });
        self.register_step(!undo, action);
    }

    pub fn programmatic(&self, text: bool, change: impl FnOnce()) {
        let delegate = self.input_delegate();
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            if text {
                delegate.textWillChange(me);
            }
            delegate.selectionWillChange(me);
        }
        change();
        if let Some(delegate) = &delegate {
            delegate.selectionDidChange(me);
            if text {
                delegate.textDidChange(me);
            }
        }
        if let Some(controller) = self.controller() {
            controller.text_did_edit();
        }
    }

    pub fn select_programmatically(&self, offset: usize) {
        let Some(core) = self.core() else { return };
        self.programmatic(false, || {
            core.select(offset, offset, false);
            core.close_undo_group();
        });
        if let Some(controller) = self.controller() {
            controller.selection_did_move(true);
        }
    }

    pub fn history(&self) -> Retained<NSUndoManager> {
        self.ivars().history.clone()
    }
}
