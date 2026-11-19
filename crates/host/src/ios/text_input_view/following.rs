use host_contract::{InputChanges, TextInputRequest};
use objc2::DefinedClass;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_ui_kit::{UITextInput, UITextInputDelegate, UITextSelectionDisplayInteraction};

use super::TextInputView;

impl TextInputView {
    /// Tells UIKit what the app asked of text input, in order.
    ///
    /// `Start` lets the view take the keyboard and gives UIKit the kind of text; the keyboard rises when the person
    /// taps the text and `UITextInteraction` makes the view first responder, not at `Start`. `Stop` lets the keyboard
    /// go. A change the app made is told to UIKit after it, as `textWillChange:` and `textDidChange:` together, and
    /// `selectionWillChange:` and `selectionDidChange:` together, and the caret and selection are drawn again.
    pub fn follow(&self, requests: Vec<TextInputRequest>) {
        for request in requests {
            match request {
                TextInputRequest::Start(content_type) => {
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
            }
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
        let delegate = self.input_delegate();
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            if changes.text {
                delegate.textWillChange(me);
            }
            if changes.text || changes.selection {
                delegate.selectionWillChange(me);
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
