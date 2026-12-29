use crate::{Block, BlockId, TextOffset};

/// Which side of its text offset a text position keeps to: the character before it or the one after.
///
/// It matters only where a line breaks inside a word, where one text offset is both the end of a line and the start
/// of the next: a text position that keeps to the character before sits at the end of the line, and one that keeps
/// to the character after sits at the start of the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Affinity {
    /// With the character before: at the end of a line.
    Before,
    /// With the character after: at the start of a line. Every text position keeps to it unless a press past the
    /// end of a line or a move to a line's end puts it at the end of that line.
    #[default]
    After,
}

/// A place in a notebook's text: a block, a text offset in it, and the affinity that says which line it is on where
/// a line breaks inside a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextPosition {
    /// The block.
    pub block: BlockId,
    /// The place in the block's text.
    pub text_offset: TextOffset,
    /// Which side of the text offset the text position keeps to.
    pub affinity: Affinity,
}

impl TextPosition {
    /// The text position at `text_offset` in `block`, keeping to the character after it.
    #[must_use]
    pub const fn new(block: BlockId, text_offset: TextOffset) -> Self {
        Self {
            block,
            text_offset,
            affinity: Affinity::After,
        }
    }

    /// The start of the text of the block `block`.
    #[must_use]
    pub const fn start_of(block: BlockId) -> Self {
        Self::new(block, TextOffset::START)
    }

    /// The end of the text of `block`.
    #[must_use]
    pub fn end_of(block: &Block) -> Self {
        Self::new(block.id(), TextOffset::end_of(block.text()))
    }

    /// Whether `other` is at the same text offset of the same block, whatever the affinity of either.
    #[must_use]
    pub fn is_at(&self, other: Self) -> bool {
        self.block == other.block && self.text_offset == other.text_offset
    }
}

/// The text of a selection, between two text positions: where the selection anchor and the selection head lie in the
/// text.
///
/// The head can come before the anchor, and the two can be in different blocks and notes. Which comes first in the
/// notebook is a matter of the blocks' order, which a text selection does not know. Every edit, the undo history and
/// the platform's text input see a [`Selection`] as this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextSelection {
    /// The selection anchor: where the selection began.
    pub anchor: TextPosition,
    /// The selection head: the end that moves.
    pub head: TextPosition,
}

impl TextSelection {
    /// The caret at `position`: a selection that begins and ends there.
    #[must_use]
    pub const fn caret(position: TextPosition) -> Self {
        Self {
            anchor: position,
            head: position,
        }
    }

    /// Whether it holds no text: its anchor and head are at one text offset of one block, whatever their affinity.
    #[must_use]
    pub fn is_caret(&self) -> bool {
        self.anchor.is_at(self.head)
    }

    /// The caret's text position, or `None` when it holds text.
    #[must_use]
    pub fn caret_position(&self) -> Option<TextPosition> {
        self.is_caret().then_some(self.head)
    }

    /// The same text selected from its other end: the anchor and the head change places.
    #[must_use]
    pub const fn reversed(&self) -> Self {
        Self {
            anchor: self.head,
            head: self.anchor,
        }
    }
}

impl From<TextSelection> for Selection {
    fn from(text: TextSelection) -> Self {
        Self::of_text(text)
    }
}

/// One of a selection's two ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectionEnd {
    /// A text position.
    Text(TextPosition),
    /// The start of a note's note date, named by the note's first block. It lies after every text position of the
    /// note before and before every text position of its own note.
    NoteDateStart(BlockId),
}

impl SelectionEnd {
    /// The end as a text position: the start of a note date reads as its note's first text position.
    #[must_use]
    pub const fn text_position(&self) -> TextPosition {
        match self {
            Self::Text(position) => *position,
            Self::NoteDateStart(first_block) => TextPosition::start_of(*first_block),
        }
    }

    /// Whether it is the start of a note date.
    #[must_use]
    pub const fn is_note_date_start(&self) -> bool {
        matches!(self, Self::NoteDateStart(_))
    }

    /// Whether it comes before `other` in the notebook, where `place` says how many blocks come before a block. It is
    /// `false` when the place of either's block is not known.
    #[must_use]
    pub fn comes_before(&self, other: Self, place: impl Fn(BlockId) -> Option<usize>) -> bool {
        let order = |end: Self| {
            let position = end.text_position();
            place(position.block)
                .map(|block| (block, position.text_offset, !end.is_note_date_start()))
        };
        matches!((order(*self), order(other)), (Some(one), Some(other)) if one < other)
    }
}

/// A stretch of a notebook between two selection ends, the selection anchor and the selection head.
///
/// It holds the text between them and each note date that lies between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Selection {
    /// The selection anchor: where the selection began.
    pub anchor: SelectionEnd,
    /// The selection head: the end that moves.
    pub head: SelectionEnd,
}

impl Selection {
    /// The caret at `position`: a selection that begins and ends there.
    #[must_use]
    pub const fn caret(position: TextPosition) -> Self {
        Self::of_text(TextSelection::caret(position))
    }

    /// The selection whose two ends are the text positions of `text`.
    #[must_use]
    pub const fn of_text(text: TextSelection) -> Self {
        Self {
            anchor: SelectionEnd::Text(text.anchor),
            head: SelectionEnd::Text(text.head),
        }
    }

    /// The selection of the note date above `first_block`, its note's first block, alone.
    #[must_use]
    pub const fn of_note_date(first_block: BlockId) -> Self {
        Self {
            anchor: SelectionEnd::NoteDateStart(first_block),
            head: SelectionEnd::Text(TextPosition::start_of(first_block)),
        }
    }

    /// The selection of the note date above `first_block`, its note's first block, alone, with the start of the note
    /// date at the same one of its two ends as this selection of a note date alone has it.
    #[must_use]
    pub const fn with_note_date_above(&self, first_block: BlockId) -> Self {
        let note_date = Self::of_note_date(first_block);
        if self.head.is_note_date_start() {
            note_date.reversed()
        } else {
            note_date
        }
    }

    /// The same stretch selected from its other end: the anchor and the head change places.
    #[must_use]
    pub const fn reversed(&self) -> Self {
        Self {
            anchor: self.head,
            head: self.anchor,
        }
    }

    /// Its two ends in notebook order, where `place` says how many blocks come before a block.
    #[must_use]
    pub fn in_order(
        &self,
        place: impl Fn(BlockId) -> Option<usize>,
    ) -> (SelectionEnd, SelectionEnd) {
        if self.head.comes_before(self.anchor, place) {
            (self.head, self.anchor)
        } else {
            (self.anchor, self.head)
        }
    }

    /// Whether it holds the note date above `first_block`, its note's first block, where `place` says how many blocks
    /// come before a block: the start of the note date and the text position just after it both lie within it.
    #[must_use]
    pub fn holds_note_date_above(
        &self,
        first_block: BlockId,
        place: impl Fn(BlockId) -> Option<usize>,
    ) -> bool {
        let known = [
            first_block,
            self.anchor.text_position().block,
            self.head.text_position().block,
        ]
        .into_iter()
        .all(|block| place(block).is_some());
        let (start, end) = self.in_order(&place);
        let date = Self::of_note_date(first_block);
        known && !date.anchor.comes_before(start, &place) && !end.comes_before(date.head, &place)
    }

    /// The text it holds, as edits and the platform see it.
    #[must_use]
    pub const fn text(&self) -> TextSelection {
        TextSelection {
            anchor: self.anchor.text_position(),
            head: self.head.text_position(),
        }
    }

    /// Whether the selection is a caret: its ends are at one text offset of one block, whatever their affinity.
    #[must_use]
    pub fn is_caret(&self) -> bool {
        let at_a_date = self.anchor.is_note_date_start() || self.head.is_note_date_start();
        !at_a_date && self.text().is_caret()
    }

    /// The caret's text position, or `None` when the selection is not a caret.
    #[must_use]
    pub fn caret_position(&self) -> Option<TextPosition> {
        self.is_caret().then(|| self.head.text_position())
    }

    /// Whether it holds a note date and no text.
    #[must_use]
    pub fn holds_a_note_date_alone(&self) -> bool {
        !self.is_caret() && self.text().is_caret()
    }
}
