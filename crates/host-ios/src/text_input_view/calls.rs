use host_contract::TextCommand;
use objc2::DefinedClass;
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2_ui_kit::{UITextInputDelegate, UITextInputTokenizer};

use super::TextInputView;
use crate::line_tokenizer::LineTokenizer;
use crate::text_positions::TextRange;
use host_apple::Utf16Range;

impl TextInputView {
    pub(super) fn input_delegate(
        &self,
    ) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars()
            .input_delegate
            .borrow()
            .as_ref()
            .and_then(Weak::load)
    }

    pub(super) fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
        let tokenizer = self
            .ivars()
            .tokenizer
            .get_or_init(|| LineTokenizer::new(self));
        ProtocolObject::from_retained(tokenizer.clone())
    }

    pub(super) fn send_command(&self, command: TextCommand) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(|host, now| host.send_text_command(command, now));
        }
    }

    pub(super) fn note_selection_set(&self, range: Utf16Range) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening(
                "selection set by the platform",
                &format!("start={} end={}", range.start, range.end),
            );
        }
    }

    pub(super) fn note_selection_changed_unless(&self, range: Utf16Range) {
        let unchanged = self
            .selected()
            .and_then(|selected| TextRange::units_of(&selected))
            == Some(range);
        if let (false, Some(watch)) = (unchanged, self.ivars().tap_watch.get()) {
            watch.note_selection_changed();
        }
    }

    pub(super) fn note_typed(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("text typed", "");
            scroll_view.note_typing();
        }
    }

    pub(super) fn note_composing(&self) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_typing();
        }
    }

    pub(super) fn send_typed_command(&self, command: TextCommand) {
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.with_host(|host, now| host.send_typed_command(command, now));
        }
    }
}
