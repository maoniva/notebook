use host_contract::{InputChanges, TextCommand, TextInputRequest};
use objc2::DefinedClass;
use objc2::MainThreadOnly;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_ui_kit::{UITextInput, UITextInputDelegate, UITextSelectionDisplayInteraction};

use super::TextInputView;
use crate::text_positions::TextPosition;
use host_apple::Utf16Range;

impl TextInputView {
    /// Tells UIKit what the app asked of text input, in order.
    ///
    /// `Start` lets the view take the keyboard and gives UIKit the kind of text; the keyboard rises when the person
    /// taps the text and `UITextInteraction` makes the view first responder, not at `Start`, or when the app asks
    /// with `RaiseKeyboard`, as for a note just made, a launch to a blank note or a tap on the paper beside a note.
    /// `Stop` lets the keyboard go. A change the app made is told to UIKit after it, as `textWillChange:` and
    /// `textDidChange:` together, and `selectionWillChange:` and `selectionDidChange:` together, and the caret and
    /// selection are drawn again. Told that the selection will change, the keyboard may accept a correction it holds
    /// and collapse the selection, which is the app's new one by then, so what the platform selects during that call is
    /// left out.
    pub fn follow(&self, requests: Vec<TextInputRequest>) {
        for request in requests {
            match request {
                TextInputRequest::Start { content_type, .. } => {
                    let changed =
                        self.ivars().content_type.replace(Some(content_type)) != Some(content_type);
                    if changed && self.isFirstResponder() {
                        self.reloadInputViews();
                    }
                }
                TextInputRequest::Stop => {
                    self.ivars().content_type.set(None);
                    if self.isFirstResponder() {
                        self.resignFirstResponder();
                    }
                }
                TextInputRequest::Changed(changes) => self.tell_changes(changes),
                TextInputRequest::EndComposing => self.end_composing(),
                TextInputRequest::RaiseKeyboard => {
                    if !self.isFirstResponder() {
                        self.becomeFirstResponder();
                    }
                }
            }
        }
    }

    /// Stops answering the platform without a word to the app, as the host's other text input view answers from now on.
    pub fn stop_answering(&self) {
        self.ivars().content_type.set(None);
    }

    pub(super) fn tell_keyboard_came_up(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_keyboard_came_up();
        }
    }

    /// Draws the caret and the selection again where the document now puts them, as after the scroll view's
    /// content moved under them.
    pub fn redraw_selection(&self) {
        for interaction in &self.interactions() {
            let object: &AnyObject = interaction.as_ref();
            if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>() {
                display.setNeedsSelectionUpdate();
            }
        }
    }

    /// Moves the selection and tells UIKit's input delegate around the move, whoever asked for it: UIKit itself
    /// through `setSelectedTextRange:`, or a script. The keyboard works out whether to offer a capital only when
    /// told, so a paragraph that a triple tap selects is otherwise typed over in lowercase. While the keyboard floats
    /// the caret it is not told: told of each step, it took the caret passing a word and a space as that word typed,
    /// and replaced it with its correction (`docs/research/ios-space-bar-caret.md`).
    pub fn select_and_tell(&self, range: Utf16Range) {
        let delegate = self
            .input_delegate()
            .filter(|_| !self.ivars().floating.is_floating());
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            delegate.selectionWillChange(me);
        }
        self.with_document(|document| document.set_selected_range(range));
        if let Some(delegate) = &delegate {
            delegate.selectionDidChange(me);
        }
        self.redraw_selection();
        if self.ivars().floating.is_floating() {
            self.show_floating_caret();
        }
    }

    pub(super) fn keep_selection_for_caret_tap(&self, refused: Utf16Range) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening(
                "selection kept for a tap on the caret",
                &format!("refused start={} end={}", refused.start, refused.end),
            );
        }
        self.tell_selection_as_it_is();
        self.redraw_selection();
    }

    pub(super) fn let_keyboard_correct_before_the_app_selects(&self) {
        self.tell_selection_as_it_is();
    }

    fn tell_selection_as_it_is(&self) {
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = self.input_delegate() {
            delegate.selectionWillChange(me);
            delegate.selectionDidChange(me);
        }
    }

    /// Undoes or redoes the app's latest change, as the app's undo command does.
    pub fn undo_or_redo(&self, undo: bool) {
        self.send_command(if undo {
            TextCommand::Undo
        } else {
            TextCommand::Redo
        });
    }

    /// The caret's rectangle `units` code units into the input text, in the window's coordinates.
    pub fn caret_rect_on_screen(&self, units: usize) -> CGRect {
        let position = TextPosition::at(self.mtm(), units);
        let rect = self.caret_rect(&position);
        self.convertRect_toView(rect, None)
    }

    /// How many code units into the input text the position nearest `point`, in the window's coordinates, is.
    pub fn units_at_screen_point(&self, point: CGPoint) -> Option<usize> {
        let in_view = self.convertPoint_fromView(point, None);
        self.closest(in_view, None)
            .and_then(|position| TextPosition::units_of(&position))
    }

    pub(super) fn show_selection(&self) {
        for interaction in &self.interactions() {
            let object: &AnyObject = interaction.as_ref();
            if let Some(display) = object.downcast_ref::<UITextSelectionDisplayInteraction>() {
                display.setActivated(true);
                display.setNeedsSelectionUpdate();
            }
        }
    }

    fn tell_changes(&self, changes: InputChanges) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("change told to the platform", &format!("{changes:?}"));
        }
        let delegate = self.input_delegate();
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            if changes.text {
                delegate.textWillChange(me);
            }
            if changes.text || changes.selection {
                self.ivars().telling_of_app_selection.set(true);
                delegate.selectionWillChange(me);
                self.ivars().telling_of_app_selection.set(false);
                delegate.selectionDidChange(me);
            }
            if changes.text {
                delegate.textDidChange(me);
            }
        }
        self.redraw_selection();
    }

    fn end_composing(&self) {
        let delegate = self.input_delegate();
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            delegate.textWillChange(me);
        }
        self.with_document(|document| {
            document.unmark_text();
        });
        if let Some(delegate) = &delegate {
            delegate.textDidChange(me);
        }
        self.redraw_selection();
    }
}
