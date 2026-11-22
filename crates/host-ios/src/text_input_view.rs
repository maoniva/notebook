mod answers;
mod calls;
mod edge_scrolling;
mod edit_menu;
mod floating;
mod following;
mod tap_watch;
mod touches;

use std::cell::{Cell, OnceCell, RefCell};

use host_contract::{InputContentType, TextCommand, TextDirection, TextUnit};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSItemProvider,
    NSObject, NSObjectProtocol, NSRange, NSSet, NSString,
};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    NSWritingDirection, UIColor, UIEditMenuConfiguration, UIEditMenuInteraction,
    UIEditMenuInteractionDelegate, UIEvent, UIGestureRecognizer, UIKeyInput, UIMenu, UIMenuElement,
    UIPasteConfigurationSupporting, UIPress, UIPressesEvent, UIResponder, UIReturnKeyType,
    UITextAutocapitalizationType, UITextAutocorrectionType, UITextInput, UITextInputDelegate,
    UITextInputTokenizer, UITextInputTraits, UITextInteraction, UITextInteractionMode,
    UITextLayoutDirection, UITextPosition, UITextRange, UITextSelectionRect,
    UITextSpellCheckingType, UITextStorageDirection, UITouch, UIView,
};

use super::line_tokenizer::LineTokenizer;
use super::scroll_view::HostScrollView;
use super::text_positions::{TextPosition, TextRange};
use edge_scrolling::HandleDrag;
use floating::FloatingCaretState;
use host_apple::{Utf16Document, Utf16Range};
use tap_watch::TapWatch;

/// What the text input view keeps between UIKit's calls.
pub struct TextInputIvars {
    scroll_view: Weak<HostScrollView>,
    input_delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<LineTokenizer>>,
    content_type: Cell<Option<InputContentType>>,
    app_touches: RefCell<Vec<usize>>,
    toolbar_touches: RefCell<Vec<usize>>,
    paper_touches: RefCell<Vec<usize>>,
    app_keys: RefCell<Vec<isize>>,
    edit_menu: OnceCell<Retained<UIEditMenuInteraction>>,
    tap_watch: OnceCell<Retained<TapWatch>>,
    handle_drag: HandleDrag,
    floating: FloatingCaretState,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostTextInputView"]
    #[ivars = TextInputIvars]
    pub struct TextInputView;

    impl TextInputView {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            self.ivars().content_type.get().is_some()
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            // SAFETY: `becomeFirstResponder` takes no arguments and returns whether the view became first responder.
            let became: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if became {
                self.show_selection();
            }
            became
        }

        #[unsafe(method(canPerformAction:withSender:))]
        fn can_perform_action(&self, action: Sel, sender: Option<&AnyObject>) -> bool {
            self.allows_action(action, sender)
        }

        #[unsafe(method(copy:))]
        fn copy_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::Copy);
        }

        #[unsafe(method(cut:))]
        fn cut_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::Cut);
        }

        #[unsafe(method(paste:))]
        fn paste_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::Paste);
        }

        #[unsafe(method(selectAll:))]
        fn select_all_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::SelectAll);
        }

        #[unsafe(method(toggleBoldface:))]
        fn toggle_boldface_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::ToggleBold);
        }

        #[unsafe(method(toggleItalics:))]
        fn toggle_italics_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::ToggleItalic);
        }

        #[unsafe(method(toggleUnderline:))]
        fn toggle_underline_action(&self, _sender: Option<&AnyObject>) {
            self.send_command(TextCommand::ToggleUnderline);
        }

        #[unsafe(method_id(editMenuForTextRange:suggestedActions:))]
        fn edit_menu_for_text_range(
            &self,
            _range: &UITextRange,
            _suggested: &NSArray<UIMenuElement>,
        ) -> Option<Retained<UIMenu>> {
            self.tell_edit_menu_wanted();
            Some(self.menu_shown_by_itself())
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            self.lets_gesture_begin(recognizer)
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn touches_began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touches_down(touches, event);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn touches_moved(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touches_moved_on(touches, event);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn touches_ended(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touches_up(touches, event, false);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touches_up(touches, event, true);
        }

        #[unsafe(method(removeFloatingCaret:))]
        fn remove_floating_caret_later(&self, _ignored: Option<&AnyObject>) {
            self.remove_floating_caret();
        }

        #[unsafe(method(scrollAtHandleEdge:))]
        fn scroll_at_handle_edge(&self, display_link: &CADisplayLink) {
            self.scroll_at_edge(display_link.timestamp());
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            self.presses_down(presses, event);
        }

        #[unsafe(method(pressesEnded:withEvent:))]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            self.presses_up(presses, event, false);
        }

        #[unsafe(method(pressesCancelled:withEvent:))]
        fn presses_cancelled(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            self.presses_up(presses, event, true);
        }
    }

    unsafe impl NSObjectProtocol for TextInputView {}

    unsafe impl UIPasteConfigurationSupporting for TextInputView {
        #[unsafe(method(pasteItemProviders:))]
        fn paste_item_providers(&self, _providers: &NSArray<NSItemProvider>) {
            self.paste_from_paste_control();
        }

        #[unsafe(method(canPasteItemProviders:))]
        fn can_paste_item_providers(&self, _providers: &NSArray<NSItemProvider>) -> bool {
            true
        }
    }

    unsafe impl UIEditMenuInteractionDelegate for TextInputView {
        #[unsafe(method_id(editMenuInteraction:menuForConfiguration:suggestedActions:))]
        fn menu_for_configuration(
            &self,
            _interaction: &UIEditMenuInteraction,
            _configuration: &UIEditMenuConfiguration,
            suggested: &NSArray<UIMenuElement>,
        ) -> Option<Retained<UIMenu>> {
            Some(self.menu_asked_for(suggested))
        }
    }

    unsafe impl UITextInputTraits for TextInputView {
        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            self.autocapitalization()
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            self.autocorrection()
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking_type(&self) -> UITextSpellCheckingType {
            self.spell_checking()
        }

        #[unsafe(method(returnKeyType))]
        fn return_key_type(&self) -> UIReturnKeyType {
            self.return_key()
        }
    }

    unsafe impl UIKeyInput for TextInputView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.with_document(|document| !document.is_empty()).unwrap_or(false)
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.note_typed();
            let text = text.to_string();
            self.with_document(|document| document.insert_text(&text, None));
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.note_typed();
            self.send_typed_command(TextCommand::Delete {
                direction: TextDirection::Backward,
                unit: TextUnit::Character,
            });
        }
    }

    unsafe impl UITextInput for TextInputView {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            self.text_in(range)
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &UITextRange, text: &NSString) {
            if let Some(range) = TextRange::units_of(range) {
                let text = text.to_string();
                self.with_document(|document| document.replace(range, &text));
            }
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            self.selected()
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            if let Some(range) = range.and_then(TextRange::units_of) {
                self.note_selection_set(range);
                self.note_selection_changed_unless(range);
                self.select_and_tell(range);
                if self.ivars().floating.is_floating() {
                    self.show_floating_caret();
                }
            }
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
            let text = text.map(NSString::to_string).unwrap_or_default();
            let selected = Utf16Range {
                start: selected.location,
                end: selected.location.saturating_add(selected.length),
            };
            self.with_document(|document| document.set_marked_text(&text, selected, None));
            self.note_composing();
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.with_document(|document| {
            document.unmark_text();
        });
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Retained<UITextPosition> {
            TextPosition::at(self.mtm(), 0)
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            let end = self.with_document(|document| document.len()).unwrap_or(0);
            TextPosition::at(self.mtm(), end)
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range_from_position(
            &self,
            from: &UITextPosition,
            to: &UITextPosition,
        ) -> Option<Retained<UITextRange>> {
            self.range_between(from, to)
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_from_position_offset(
            &self,
            position: &UITextPosition,
            offset: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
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
            answers::compare(position, other)
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_from_position(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            answers::distance(from, to)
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
        fn position_within_range(
            &self,
            range: &UITextRange,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            answers::farthest(self.mtm(), range, direction)
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn character_range_by_extending(
            &self,
            position: &UITextPosition,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextRange>> {
            self.extended(position, direction)
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn base_writing_direction(
            &self,
            _position: &UITextPosition,
            _direction: UITextStorageDirection,
        ) -> NSWritingDirection {
            NSWritingDirection::LeftToRight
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
            self.closest(self.keyboard_point_in_text(point), None)
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_position_within(
            &self,
            point: CGPoint,
            range: &UITextRange,
        ) -> Option<Retained<UITextPosition>> {
            self.closest(point, TextRange::units_of(range))
        }

        #[unsafe(method(beginFloatingCursorAtPoint:))]
        fn begin_floating_cursor(&self, point: CGPoint) {
            self.begin_floating_caret(point);
        }

        #[unsafe(method(updateFloatingCursorAtPoint:))]
        fn update_floating_cursor(&self, point: CGPoint) {
            self.move_floating_caret(point);
        }

        #[unsafe(method(endFloatingCursor))]
        fn end_floating_cursor(&self) {
            self.end_floating_caret();
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range_at_point(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            self.character_range(point)
        }

        #[unsafe(method_id(textInputView))]
        fn text_input_view(&self) -> Retained<UIView> {
            Retained::into_super(objc2::Message::retain(self))
        }

        #[unsafe(method(selectionAffinity))]
        fn selection_affinity(&self) -> UITextStorageDirection {
            if self.with_document(|document| document.is_selection_backward()) == Some(true) {
                UITextStorageDirection::Backward
            } else {
                UITextStorageDirection::Forward
            }
        }

        #[unsafe(method(setSelectionAffinity:))]
        fn set_selection_affinity(&self, _affinity: UITextStorageDirection) {}
    }
);

impl TextInputView {
    /// A view for the text in `scroll_view`'s content, with `UITextInteraction` on it.
    pub fn new(mtm: MainThreadMarker, scroll_view: &HostScrollView) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextInputIvars {
            scroll_view: Weak::from(scroll_view),
            input_delegate: RefCell::new(None),
            tokenizer: OnceCell::new(),
            content_type: Cell::new(None),
            app_touches: RefCell::new(Vec::new()),
            toolbar_touches: RefCell::new(Vec::new()),
            paper_touches: RefCell::new(Vec::new()),
            app_keys: RefCell::new(Vec::new()),
            edit_menu: OnceCell::new(),
            tap_watch: OnceCell::new(),
            handle_drag: HandleDrag::default(),
            floating: FloatingCaretState::default(),
        });
        // SAFETY: `init` is UIView's initialiser that takes no arguments, and gives a view with an empty frame.
        let view: Retained<Self> = unsafe { msg_send![super(this), init] };
        view.setBackgroundColor(Some(&UIColor::clearColor()));
        let interaction =
            UITextInteraction::textInteractionForMode(UITextInteractionMode::Editable, mtm);
        let responder: &UIResponder = view.as_ref();
        // SAFETY: the interaction holds its text input weakly; the view holds the interaction, so it lives as long.
        unsafe { interaction.setTextInput(Some(responder)) };
        view.addInteraction(ProtocolObject::from_ref(&*interaction));
        view.take_edit_menu_and_paste();
        let tap_watch = TapWatch::new(mtm);
        view.addGestureRecognizer(&tap_watch);
        let _ = view.ivars().tap_watch.set(tap_watch);
        view
    }

    /// Lets the app's text input document answer, counted in UTF-16 code units, unless the host is busy or nothing
    /// takes text.
    pub fn with_document<R>(&self, call: impl FnOnce(&mut Utf16Document<'_>) -> R) -> Option<R> {
        self.with_document_at(|document, _| call(document))
    }

    fn with_document_at<R>(
        &self,
        call: impl FnOnce(&mut Utf16Document<'_>, f64) -> R,
    ) -> Option<R> {
        let scroll_view = self.ivars().scroll_view.load()?;
        scroll_view
            .with_host(|host, now| {
                let offset = host.text_input_scroller_offset();
                host.with_text_input_at(now, |document| call(document, offset))
            })
            .flatten()
    }
}
