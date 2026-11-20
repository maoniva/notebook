use host_contract::{ComposingClause, Composition, InputRange, input_offset_from_utf16};

use super::{Utf16Document, Utf16Range};

/// A clause of composing text in UTF-16 code units, relative to the composing text's start, and whether it is the
/// one being converted: what `AppKit`'s marked string says with its underlines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf16Clause {
    /// The clause.
    pub range: Utf16Range,
    /// Whether the input method converts this clause now, which it underlines more heavily.
    pub active: bool,
}

/// Composing text as `AppKit`'s `setMarkedText:selectedRange:replacementRange:` gives it: the text, the selection
/// within it and its clauses, in code units of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkedText<'a> {
    /// The composing text.
    pub text: &'a str,
    /// The selection within it.
    pub selected_in_text: Utf16Range,
    /// Its clauses, which may be none.
    pub clauses: &'a [Utf16Clause],
}

impl Utf16Document<'_> {
    /// Makes the marked text the composing text, with its clauses, as [`Self::set_marked_text`] does with none.
    pub fn set_marked_text_in_clauses(
        &mut self,
        marked: MarkedText<'_>,
        replacement: Option<Utf16Range>,
    ) {
        let MarkedText {
            text,
            selected_in_text,
            clauses,
        } = marked;
        let range = self.target_range(replacement);
        let bytes_in_text = |range: Utf16Range| InputRange {
            start: input_offset_from_utf16(text, range.start),
            end: input_offset_from_utf16(text, range.end),
        };
        self.document.set_composing(Composition {
            range,
            text: text.to_owned(),
            selection_in_text: bytes_in_text(selected_in_text),
            clauses: clauses
                .iter()
                .map(|clause| ComposingClause {
                    range: bytes_in_text(clause.range),
                    active: clause.active,
                })
                .collect(),
        });
        self.read_again();
    }
}
