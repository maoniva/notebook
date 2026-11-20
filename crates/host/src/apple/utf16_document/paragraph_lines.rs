use host_contract::{TextDirection, TextUnit};

use super::{Utf16Document, Utf16Range};

/// The lines or paragraphs of a document's text, as `UITextInputTokenizer` asks for them, where a paragraph ends at
/// a line break and a line is what the document's unit boundaries of a line give.
pub struct ParagraphLines<'d, 'a> {
    /// The document.
    pub document: &'d Utf16Document<'a>,
    /// The unit: [`TextUnit::Line`] or [`TextUnit::Paragraph`].
    pub unit: TextUnit,
}

impl std::fmt::Debug for ParagraphLines<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParagraphLines")
            .field("unit", &self.unit)
            .finish_non_exhaustive()
    }
}

impl ParagraphLines<'_, '_> {
    fn is_paragraph_end(&self, units: usize) -> bool {
        units >= self.document.len() || self.document.text(range(units, units + 1)) == "\n"
    }

    fn is_paragraph_start(&self, units: usize) -> bool {
        units == 0 || self.document.text(range(units - 1, units)) == "\n"
    }

    fn forward(&self, units: usize) -> Option<usize> {
        self.document
            .unit_boundary(units, self.unit, TextDirection::Forward)
    }

    fn backward(&self, units: usize) -> Option<usize> {
        self.document
            .unit_boundary(units, self.unit, TextDirection::Backward)
    }

    /// The end of the unit after `units`, or `None` at the end of the text.
    #[must_use]
    pub fn end_after(&self, units: usize) -> Option<usize> {
        if units >= self.document.len() {
            return None;
        }
        if !self.is_paragraph_end(units) {
            return self.forward(units);
        }
        let next_start = units + 1;
        if self.is_paragraph_end(next_start) {
            Some(next_start)
        } else {
            self.forward(next_start)
        }
    }

    /// The start of the unit before `units`, or `None` at the start of the text.
    #[must_use]
    pub fn start_before(&self, units: usize) -> Option<usize> {
        if units == 0 {
            return None;
        }
        if !self.is_paragraph_start(units) {
            return self.backward(units);
        }
        let previous_end = units - 1;
        if self.is_paragraph_start(previous_end) {
            Some(previous_end)
        } else {
            self.backward(previous_end)
        }
    }

    /// Whether `units` is the end of a unit.
    #[must_use]
    pub fn is_end(&self, units: usize) -> bool {
        self.is_paragraph_end(units)
            || self
                .start_before(units)
                .and_then(|start| self.end_after(start))
                == Some(units)
    }

    /// Whether `units` is the start of a unit.
    #[must_use]
    pub fn is_start(&self, units: usize) -> bool {
        self.is_paragraph_start(units)
            || self.end_after(units).and_then(|end| self.start_before(end)) == Some(units)
    }

    /// Whether `units` lies within a unit, looking forward or backward.
    #[must_use]
    pub fn is_within(&self, units: usize, forward: bool) -> bool {
        if forward {
            !self.is_paragraph_end(units)
        } else {
            !self.is_start(units)
        }
    }

    /// The unit that encloses `units`, looking forward or backward, or `None` where `units` lies within none.
    #[must_use]
    pub fn enclosing(&self, units: usize, forward: bool) -> Option<Utf16Range> {
        if !self.is_within(units, forward) {
            return None;
        }
        let start = if self.is_start(units) {
            units
        } else {
            self.start_before(units)?
        };
        let end = if !forward && self.is_end(units) {
            units
        } else {
            self.end_after(units)?
        };
        Some(range(start, end))
    }
}

const fn range(start: usize, end: usize) -> Utf16Range {
    Utf16Range { start, end }
}
