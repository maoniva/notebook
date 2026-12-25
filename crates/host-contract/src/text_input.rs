use geometry::{Point, Rect};

/// What has the keyboard's focus, as the platform's input system sees it: the input text, the selection and the
/// composing text, with where they sit on screen.
///
/// Queries take `&self` and changes take `&mut self`. A change made through the document is never reported back
/// with [`TextInputRequest::Changed`](crate::TextInputRequest::Changed). Every offset the document returns lies on
/// a character boundary within the input text. An offset given to it that falls inside a character is moved back to
/// that character's start, and one beyond the end is moved to the end.
pub trait TextInputDocument {
    /// Where the input text ends.
    fn text_len(&self) -> InputOffset;

    /// The text in a range.
    fn text_in_range(&self, range: InputRange) -> String;

    /// The selection, composing text included.
    fn selection(&self) -> InputSelection;

    /// Where the composing text is, if there is any.
    fn composing_range(&self) -> Option<InputRange>;

    /// One rectangle for each line the range touches, with the part of the range on that line.
    fn line_rects(&self, range: InputRange) -> Vec<RangeRect>;

    /// One rectangle for each character in the range, with its range.
    fn character_rects(&self, range: InputRange) -> Vec<RangeRect>;

    /// The caret's rectangle at an offset, as the app would draw it.
    fn caret_rect(&self, offset: InputOffset) -> Rect;

    /// The offset nearest a point. A point above or below the input text gives its start or end.
    fn offset_at_point(&self, point: Point) -> InputOffset;

    /// The nearest boundary of a unit strictly after (`Forward`) or before (`Backward`) the offset, or `None` when
    /// there is none before the input text's end or start.
    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset>;

    /// The writing direction at an offset.
    fn writing_direction(&self, offset: InputOffset) -> WritingDirection;

    /// Whether what has the focus has a step that [`TextCommand::Undo`](crate::TextCommand::Undo) would reverse, for a
    /// platform whose own undo asks first. Something that keeps no undo steps has none, whatever the rest of the app
    /// has. Composing text counts as a step to undo, and leaves none to redo.
    fn has_step_to_undo(&self) -> bool;

    /// Whether what has the focus has a step that [`TextCommand::Redo`](crate::TextCommand::Redo) would make again,
    /// as [`has_step_to_undo`](Self::has_step_to_undo) says of Undo.
    fn has_step_to_redo(&self) -> bool;

    /// Replaces a range with text, ends any composition, and puts the caret after the new text.
    fn replace_range(&mut self, range: InputRange, text: &str);

    /// Replaces a range as [`replace_range`](Self::replace_range) does, for a word the platform puts in place of
    /// another, such as a suggestion a person chose or a word its keyboard corrected: it is an undo step of its own
    /// and keeps the word's formats. A document that keeps no undo steps leaves it to `replace_range`.
    fn replace_range_as_own_step(&mut self, range: InputRange, text: &str) {
        self.replace_range(range, text);
    }

    /// Replaces a range with composing text, which becomes the composing range. Empty text removes the
    /// composition, and does nothing when there is none.
    fn set_composing(&mut self, composition: Composition);

    /// Keeps the composing text as ordinary text, so there is no composition any more.
    fn end_composing(&mut self);

    /// Moves the selection.
    fn set_selection(&mut self, selection: InputSelection);
}

/// A place in the input text, in UTF-8 bytes from its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputOffset(pub usize);

/// A stretch of the input text, with `start <= end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputRange {
    /// Where the range starts.
    pub start: InputOffset,
    /// Where the range ends.
    pub end: InputOffset,
}

/// The selection in the input text. The head may come before the anchor; a caret has both equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InputSelection {
    /// The end of the selection that stays put while the selection is extended.
    pub anchor: InputOffset,
    /// The end of the selection that moves, where the caret is.
    pub head: InputOffset,
}

impl InputSelection {
    /// The range the selection covers, whichever way round it is.
    #[must_use]
    pub fn range(self) -> InputRange {
        InputRange {
            start: self.anchor.min(self.head),
            end: self.anchor.max(self.head),
        }
    }
}

/// Composing text from an input method, which replaces a range of the input text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Composition {
    /// The range the composing text replaces.
    pub range: InputRange,
    /// The composing text.
    pub text: String,
    /// The selection within the composing text, relative to its start.
    pub selection_in_text: InputRange,
    /// The clauses of the composing text, relative to its start. It may be empty.
    pub clauses: Vec<ComposingClause>,
}

/// One clause of composing text, which the input method converts as a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ComposingClause {
    /// The clause, relative to the start of the composing text.
    pub range: InputRange,
    /// Whether this is the clause being converted.
    pub active: bool,
}

/// A rectangle on screen, with the part of the input text it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangeRect {
    /// The part of the input text.
    pub range: InputRange,
    /// Where it sits, in app area coordinates.
    pub rect: Rect,
}

/// A unit of text to move or delete by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextUnit {
    /// One character.
    Character,
    /// One word.
    Word,
    /// One sentence.
    Sentence,
    /// One line as laid out.
    Line,
    /// One block.
    Paragraph,
    /// The whole input text.
    Document,
}

/// Which way along the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextDirection {
    /// Towards the end.
    Forward,
    /// Towards the start.
    Backward,
}

/// The direction text is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WritingDirection {
    /// Left to right.
    LeftToRight,
    /// Right to left.
    RightToLeft,
}
