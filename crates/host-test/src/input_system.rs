use host_contract::{
    App, ComposingClause, Composition, InputOffset, InputRange, InputSelection, TextInputDocument,
};

use crate::{CheckedDocument, TestHost};

impl<A: App> TestHost<A> {
    /// The app's text input document, for a test to ask what an input system would, or `None` when nothing that
    /// takes text has the keyboard's focus.
    pub fn text_input(&mut self) -> Option<CheckedDocument<'_>> {
        self.app
            .text_input()
            .map(|document| CheckedDocument::new(document))
    }

    /// Commits text from the input system, over the composing text if there is any and the selection otherwise, or into
    /// the field of the alert of the platform's that is open.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started or such a field takes the text.
    pub fn commit_text(&mut self, text: &str) {
        if self.platform_alert_field_takes_text(text) {
            return;
        }
        self.change_document(|document| {
            let range = composing_range_or_selection(document);
            document.replace_range(range, text);
        });
    }

    /// Sets composing text from the input system, over the composing text if there is any and the selection
    /// otherwise. `selection_in_text` and `clauses` are relative to the start of `text`.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn compose(
        &mut self,
        text: &str,
        selection_in_text: InputRange,
        clauses: Vec<ComposingClause>,
    ) {
        self.change_document(|document| {
            let range = composing_range_or_selection(document);
            document.set_composing(Composition {
                range,
                text: text.to_owned(),
                selection_in_text,
                clauses,
            });
        });
    }

    /// Ends the composition from the input system, keeping its text.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn end_composing(&mut self) {
        self.change_document(|document| document.end_composing());
    }

    /// Deletes `before_bytes` before the selection and `after_bytes` after it, as Wayland's input method does,
    /// measured from the composing text's ends while there is any, since Wayland's input methods see the text
    /// without it.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn delete_surrounding(&mut self, before_bytes: usize, after_bytes: usize) {
        self.change_document(|document| {
            let selection = composing_range_or_selection(document);
            let after = InputRange {
                start: selection.end,
                end: InputOffset(selection.end.0 + after_bytes),
            };
            let before = InputRange {
                start: InputOffset(selection.start.0.saturating_sub(before_bytes)),
                end: selection.start,
            };
            for range in [after, before] {
                if range.start < range.end {
                    document.replace_range(range, "");
                }
            }
        });
    }

    /// Replaces `range` with `text` from the input system, wherever the selection is, as macOS's and iOS's input
    /// systems may.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn replace_text(&mut self, range: InputRange, text: &str) {
        self.change_document(|document| document.replace_range(range, text));
    }

    /// Puts `text` in place of the word in `range` from the input system, as an undo step of its own, as iOS does for a
    /// suggestion a person chose and a word its keyboard corrects.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn replace_text_as_own_step(&mut self, range: InputRange, text: &str) {
        self.change_document(|document| document.replace_range_as_own_step(range, text));
    }

    /// Puts `text` in place of the selected word, as [`Self::replace_text_as_own_step`] does.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn replace_selection_as_own_step(&mut self, text: &str) {
        self.change_document(|document| {
            let selection = CheckedDocument::new(document).selection().range();
            document.replace_range_as_own_step(selection, text);
        });
    }

    /// Moves the selection from the input system, as a platform's selection gestures do.
    ///
    /// # Panics
    ///
    /// Panics unless text input is started.
    pub fn set_selection(&mut self, selection: InputSelection) {
        self.change_document(|document| document.set_selection(selection));
    }

    pub(crate) fn type_over_selection(&mut self, text: &str) {
        self.change_document(|document| {
            let selection = CheckedDocument::new(document).selection().range();
            document.replace_range(selection, text);
        });
    }

    fn change_document(&mut self, change: impl FnOnce(&mut dyn TextInputDocument)) {
        assert!(
            self.text_input_content_type.is_some(),
            "the input system changes text only while the app has started text input"
        );
        let now = self.time();
        let document = self.app.text_input_at(now).unwrap_or_else(|| {
            panic!("text input is started, but the app has no text input document")
        });
        change(document);
        self.changing_document = true;
        self.take_app_requests();
        self.changing_document = false;
    }
}

fn composing_range_or_selection(document: &dyn TextInputDocument) -> InputRange {
    let checked = CheckedDocument::new(document);
    checked
        .composing_range()
        .unwrap_or_else(|| checked.selection().range())
}
