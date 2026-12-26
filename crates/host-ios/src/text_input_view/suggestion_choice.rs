use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, msg_send, sel};
use objc2_foundation::{NSObject, NSString};
use objc2_ui_kit::{UITextInput, UITextInputDelegate, UITextRange};

use super::TextInputView;
use crate::text_positions::TextRange;

struct ChosenSuggestion {
    range: Retained<UITextRange>,
    word_menu_opened_for: String,
    text: String,
}

impl TextInputView {
    pub(super) fn put_chosen_suggestion(&self, sender: Option<&AnyObject>) {
        let Some(suggestion) = sender.and_then(suggestion_in_private_text_replacement) else {
            return;
        };
        let word_there = self.text_in(&suggestion.range).map(|word| word.to_string());
        if word_there != Some(suggestion.word_menu_opened_for) {
            return;
        }
        let Some(range) = TextRange::units_of(&suggestion.range) else {
            return;
        };
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening(
                "suggestion chosen",
                &format!("start={} end={}", range.start, range.end),
            );
        }
        let delegate = self.input_delegate();
        let me: Option<&ProtocolObject<dyn UITextInput>> = Some(ProtocolObject::from_ref(self));
        if let Some(delegate) = &delegate {
            delegate.textWillChange(me);
            delegate.selectionWillChange(me);
        }
        self.with_document(|document| document.replace_as_own_step(range, &suggestion.text));
        if let Some(delegate) = &delegate {
            delegate.selectionDidChange(me);
            delegate.textDidChange(me);
        }
        self.redraw_selection();
    }
}

fn suggestion_in_private_text_replacement(sender: &AnyObject) -> Option<ChosenSuggestion> {
    if sender.class().name() != c"UITextReplacement" {
        return None;
    }
    let sender = sender.downcast_ref::<NSObject>()?;
    let answers_all = [sel!(range), sel!(originalText), sel!(replacementText)]
        .into_iter()
        .all(|selector| sender.respondsToSelector(selector));
    if !answers_all {
        return None;
    }
    // SAFETY: the sender is UIKit's `UITextReplacement`, as was just checked, whose `range` takes nothing and gives a
    // `UITextRange` (docs/research/spelling.md); its class is checked below before it is used as one.
    let range: Option<Retained<AnyObject>> = unsafe { msg_send![sender, range] };
    // SAFETY: the sender is UIKit's `UITextReplacement`, as was just checked, whose `originalText` takes nothing and
    // gives an `NSString` (docs/research/spelling.md); its class is checked below before it is used as one.
    let original: Option<Retained<AnyObject>> = unsafe { msg_send![sender, originalText] };
    // SAFETY: the sender is UIKit's `UITextReplacement`, as was just checked, whose `replacementText` takes nothing and
    // gives an `NSString` (docs/research/spelling.md); its class is checked below before it is used as one.
    let text: Option<Retained<AnyObject>> = unsafe { msg_send![sender, replacementText] };
    let text = text?.downcast_ref::<NSString>()?.to_string();
    (!text.is_empty()).then_some(ChosenSuggestion {
        range: range?.downcast::<UITextRange>().ok()?,
        word_menu_opened_for: original?.downcast_ref::<NSString>()?.to_string(),
        text,
    })
}
