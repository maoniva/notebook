use geometry::{Point, Rect};
use host_contract::{
    InputOffset, InputRange, InputSelection, RangeRect, TextDirection, TextInputDocument, TextUnit,
    WritingDirection,
};

/// The app's text input document, for a test to ask what the platform's input system would ask.
///
/// Every offset it hands back is checked to lie on a character boundary within the input text, and a boundary of a
/// unit to lie strictly on the side it was asked for. A broken promise panics.
pub struct CheckedDocument<'a> {
    document: &'a dyn TextInputDocument,
}

impl std::fmt::Debug for CheckedDocument<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckedDocument")
            .field("text", &self.text())
            .field("selection", &self.document.selection())
            .finish()
    }
}

impl<'a> CheckedDocument<'a> {
    pub(crate) fn new(document: &'a dyn TextInputDocument) -> Self {
        Self { document }
    }

    /// The whole input text.
    ///
    /// # Panics
    ///
    /// Panics if the document's text is not as long as it says.
    #[must_use]
    pub fn text(&self) -> String {
        let text_len = self.document.text_len();
        let text = self.document.text_in_range(InputRange {
            start: InputOffset(0),
            end: text_len,
        });
        assert_eq!(
            text.len(),
            text_len.0,
            "the input text is {} bytes, but the document says it ends at {}",
            text.len(),
            text_len.0
        );
        text
    }

    /// Where the input text ends.
    #[must_use]
    pub fn text_len(&self) -> InputOffset {
        self.checked(self.document.text_len(), "text_len")
    }

    /// The text in a range.
    #[must_use]
    pub fn text_in_range(&self, range: InputRange) -> String {
        self.document.text_in_range(range)
    }

    /// The selection, composing text included.
    #[must_use]
    pub fn selection(&self) -> InputSelection {
        let selection = self.document.selection();
        self.checked(selection.anchor, "selection");
        self.checked(selection.head, "selection");
        selection
    }

    /// Where the composing text is, if there is any.
    #[must_use]
    pub fn composing_range(&self) -> Option<InputRange> {
        self.document
            .composing_range()
            .map(|range| self.checked_range(range, "composing_range"))
    }

    /// One rectangle for each line the range touches.
    #[must_use]
    pub fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.checked_range_rects(self.document.line_rects(range), "line_rects")
    }

    /// One rectangle for each character in the range.
    #[must_use]
    pub fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.checked_range_rects(self.document.character_rects(range), "character_rects")
    }

    /// The caret's rectangle at an offset.
    #[must_use]
    pub fn caret_rect(&self, offset: InputOffset) -> Rect {
        self.document.caret_rect(offset)
    }

    /// The offset nearest a point.
    #[must_use]
    pub fn offset_at_point(&self, point: Point) -> InputOffset {
        self.checked(self.document.offset_at_point(point), "offset_at_point")
    }

    /// The nearest boundary of a unit strictly after or before the offset.
    ///
    /// # Panics
    ///
    /// Panics if the boundary is not strictly on the side asked for.
    #[must_use]
    pub fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        let boundary = self.document.unit_boundary(offset, unit, direction)?;
        let strictly_beside = match direction {
            TextDirection::Forward => boundary > offset,
            TextDirection::Backward => boundary < offset,
        };
        assert!(
            strictly_beside,
            "unit_boundary({offset:?}, {unit:?}, {direction:?}) gave {boundary:?}, which is not strictly {direction:?}"
        );
        Some(self.checked(boundary, "unit_boundary"))
    }

    /// The writing direction at an offset.
    #[must_use]
    pub fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.document.writing_direction(offset)
    }

    /// Whether what has the focus has a step to undo.
    #[must_use]
    pub fn has_step_to_undo(&self) -> bool {
        self.document.has_step_to_undo()
    }

    /// Whether what has the focus has a step to redo.
    #[must_use]
    pub fn has_step_to_redo(&self) -> bool {
        self.document.has_step_to_redo()
    }

    fn checked_range_rects(&self, range_rects: Vec<RangeRect>, call: &str) -> Vec<RangeRect> {
        for range_rect in &range_rects {
            self.checked_range(range_rect.range, call);
        }
        range_rects
    }

    fn checked_range(&self, range: InputRange, call: &str) -> InputRange {
        self.checked(range.start, call);
        self.checked(range.end, call);
        assert!(
            range.start <= range.end,
            "{call} gave the range {range:?}, which ends before it starts"
        );
        range
    }

    fn checked(&self, offset: InputOffset, call: &str) -> InputOffset {
        let text = self.text();
        assert!(
            text.is_char_boundary(offset.0),
            "{call} gave {offset:?}, which is not on a character boundary within the input text {text:?}"
        );
        offset
    }
}
