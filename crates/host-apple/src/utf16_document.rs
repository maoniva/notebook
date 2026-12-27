use geometry::{Point, Rect};
use host_contract::{
    Composition, InputOffset, InputRange, InputSelection, TextDirection, TextInputDocument,
    TextUnit, input_offset_from_utf16, utf16_from_input_offset,
};

mod marked_clauses;
mod paragraph_lines;

pub use marked_clauses::{MarkedText, Utf16Clause};
pub use paragraph_lines::ParagraphLines;

/// A stretch of the input text in UTF-16 code units, with `start <= end`: what UIKit's positions and AppKit's
/// `NSRange` count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utf16Range {
    /// Where the range starts, in code units from the start of the input text.
    pub start: usize,
    /// Where the range ends, in code units from the start of the input text.
    pub end: usize,
}

impl Utf16Range {
    /// How many code units the range covers.
    #[must_use]
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Whether the range covers nothing.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// A rectangle in app area coordinates, with the part of the input text it covers in code units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Utf16Rect {
    /// The part of the input text.
    pub range: Utf16Range,
    /// Where it sits, in app area coordinates.
    pub rect: Rect,
}

/// The app's text input document as UIKit and AppKit see it: counted in UTF-16 code units, with their way of
/// placing inserted and marked text.
///
/// It reads the input text when it is made and again after each change, to convert. A count that falls between
/// the two code units of one character is taken as that character's start, and one beyond the end as the end.
pub struct Utf16Document<'a> {
    document: &'a mut dyn TextInputDocument,
    text: String,
}

impl std::fmt::Debug for Utf16Document<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Utf16Document")
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

impl<'a> Utf16Document<'a> {
    /// The document, read to convert.
    pub fn new(document: &'a mut dyn TextInputDocument) -> Self {
        let text = whole_text(document);
        Self { document, text }
    }

    /// How many code units the input text holds.
    #[must_use]
    pub fn len(&self) -> usize {
        utf16_from_input_offset(&self.text, InputOffset(self.text.len()))
    }

    /// Whether the input text is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The text in a range.
    #[must_use]
    pub fn text(&self, range: Utf16Range) -> String {
        self.document.text_in_range(self.input_range(range))
    }

    /// The code units in a range within the input text, even where an end falls between the two halves of one
    /// character: UIKit counts in the string it is given, so one unit more or less would shift its every count.
    #[must_use]
    pub fn code_units(&self, range: Utf16Range) -> Vec<u16> {
        let start = range.start.min(range.end);
        self.text
            .encode_utf16()
            .skip(start)
            .take(range.len())
            .collect()
    }

    /// `range` with each end moved to a character's start, and within the input text.
    #[must_use]
    pub fn clamped(&self, range: Utf16Range) -> Utf16Range {
        self.units_range(self.input_range(range))
    }

    /// The selection, composing text included, from its first end to its last.
    #[must_use]
    pub fn selected_range(&self) -> Utf16Range {
        self.units_range(self.document.selection().range())
    }

    /// Whether the selection head comes before the selection anchor.
    #[must_use]
    pub fn is_selection_backward(&self) -> bool {
        let selection = self.document.selection();
        selection.head < selection.anchor
    }

    /// Whether what has the keyboard's focus has a step to undo.
    #[must_use]
    pub fn has_step_to_undo(&self) -> bool {
        self.document.has_step_to_undo()
    }

    /// Whether what has the keyboard's focus has a step to redo.
    #[must_use]
    pub fn has_step_to_redo(&self) -> bool {
        self.document.has_step_to_redo()
    }

    /// Where the composing text is, if there is any.
    #[must_use]
    pub fn marked_range(&self) -> Option<Utf16Range> {
        self.document
            .composing_range()
            .map(|range| self.units_range(range))
    }

    /// One rectangle for each line the range touches, with the part of the range on that line.
    #[must_use]
    pub fn line_rects(&self, range: Utf16Range) -> Vec<Utf16Rect> {
        self.document
            .line_rects(self.input_range(range))
            .into_iter()
            .map(|line| Utf16Rect {
                range: self.units_range(line.range),
                rect: line.rect,
            })
            .collect()
    }

    /// The caret's rectangle `units` code units from the start.
    #[must_use]
    pub fn caret_rect(&self, units: usize) -> Rect {
        self.document.caret_rect(self.offset(units))
    }

    /// The count nearest a point in app area coordinates.
    #[must_use]
    pub fn units_at_point(&self, point: Point) -> usize {
        self.units(self.document.offset_at_point(point))
    }

    /// The nearest boundary of a unit strictly after or before `units`, or `None` at the input text's end or start.
    #[must_use]
    pub fn unit_boundary(
        &self,
        units: usize,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<usize> {
        self.document
            .unit_boundary(self.offset(units), unit, direction)
            .map(|offset| self.units(offset))
    }

    /// Puts a word in place of the one in a range, as an undo step of its own where the document keeps undo steps.
    pub fn replace_as_own_step(&mut self, range: Utf16Range, text: &str) {
        let range = self.input_range(range);
        self.document.replace_range_as_own_step(range, text);
        self.read_again();
    }

    /// Puts text over `replacement`, or over the composing text when the platform names no range, or else over the
    /// selection.
    pub fn insert_text(&mut self, text: &str, replacement: Option<Utf16Range>) {
        let range = self.target_range(replacement);
        self.document.replace_range(range, text);
        self.read_again();
    }

    /// Makes `text` the composing text, over `replacement` or as [`Self::insert_text`] places it, with
    /// `selected_in_text` the selection within it. Empty text removes the composition.
    pub fn set_marked_text(
        &mut self,
        text: &str,
        selected_in_text: Utf16Range,
        replacement: Option<Utf16Range>,
    ) {
        let range = self.target_range(replacement);
        let selection_in_text = InputRange {
            start: input_offset_from_utf16(text, selected_in_text.start),
            end: input_offset_from_utf16(text, selected_in_text.end),
        };
        self.document.set_composing(Composition {
            range,
            text: text.to_owned(),
            selection_in_text,
            clauses: Vec::new(),
        });
        self.read_again();
    }

    /// Keeps the composing text as ordinary text.
    pub fn unmark_text(&mut self) {
        self.document.end_composing();
        self.read_again();
    }

    /// Moves the selection to `range`, its anchor at the start and its head at the end. A range the selection
    /// already covers leaves it as it is, so a selection made backwards stays backwards.
    pub fn set_selected_range(&mut self, range: Utf16Range) {
        let range = self.input_range(range);
        if range == self.document.selection().range() {
            return;
        }
        self.document.set_selection(InputSelection {
            anchor: range.start,
            head: range.end,
        });
        self.read_again();
    }

    /// Sets the caret where it already is, so that the app draws it again after the text input ended. A selection that
    /// holds characters and a composition stay as they are.
    pub fn set_caret_anew(&mut self) {
        let caret = self.document.selection();
        if caret.anchor == caret.head && self.document.composing_range().is_none() {
            self.document.set_selection(caret);
        }
    }

    fn target_range(&self, replacement: Option<Utf16Range>) -> InputRange {
        replacement.map_or_else(
            || {
                self.document
                    .composing_range()
                    .unwrap_or_else(|| self.document.selection().range())
            },
            |range| self.input_range(range),
        )
    }

    fn read_again(&mut self) {
        self.text = whole_text(self.document);
    }

    fn offset(&self, units: usize) -> InputOffset {
        input_offset_from_utf16(&self.text, units)
    }

    fn units(&self, offset: InputOffset) -> usize {
        utf16_from_input_offset(&self.text, offset)
    }

    fn input_range(&self, range: Utf16Range) -> InputRange {
        let start = self.offset(range.start.min(range.end));
        let end = self.offset(range.end.max(range.start));
        InputRange { start, end }
    }

    fn units_range(&self, range: InputRange) -> Utf16Range {
        Utf16Range {
            start: self.units(range.start),
            end: self.units(range.end),
        }
    }
}

fn whole_text(document: &dyn TextInputDocument) -> String {
    document.text_in_range(InputRange {
        start: InputOffset(0),
        end: document.text_len(),
    })
}
