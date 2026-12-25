use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{msg_send, sel};
use objc2_foundation::{NSObject, NSString};
use objc2_ui_kit::UITextRange;

use super::TextInputView;
use crate::text_positions::TextRange;
use host_apple::Utf16Range;
use host_contract::InputChanges;

struct ChosenSuggestion {
    range: Utf16Range,
    text: String,
}

impl TextInputView {
    pub(super) fn put_chosen_suggestion(&self, sender: Option<&AnyObject>) {
        let Some(suggestion) = sender.and_then(suggestion_in_private_text_replacement) else {
            return;
        };
        self.with_document(|document| {
            document.replace_as_own_step(suggestion.range, &suggestion.text);
        });
        self.tell_changes(InputChanges {
            text: true,
            selection: true,
            geometry: false,
        });
    }
}

fn suggestion_in_private_text_replacement(sender: &AnyObject) -> Option<ChosenSuggestion> {
    let sender = sender.downcast_ref::<NSObject>()?;
    if !sender.respondsToSelector(sel!(range)) || !sender.respondsToSelector(sel!(replacementText))
    {
        return None;
    }
    // SAFETY: the sender answers `range`, as was just looked up, with no arguments and an object or nil.
    let range: Option<Retained<AnyObject>> = unsafe { msg_send![sender, range] };
    // SAFETY: the sender answers `replacementText`, as was just looked up, with no arguments and an object or nil.
    let text: Option<Retained<AnyObject>> = unsafe { msg_send![sender, replacementText] };
    let text = text?.downcast_ref::<NSString>()?.to_string();
    let range = TextRange::units_of(range?.downcast_ref::<UITextRange>()?)?;
    (!text.is_empty()).then_some(ChosenSuggestion { range, text })
}
