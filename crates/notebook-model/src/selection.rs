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

/// A stretch of a notebook's text between two text positions: the selection anchor, where it began, and the
/// selection head, the end that moves.
///
/// The head can come before the anchor, and the two can be in different blocks and notes. Which comes first in the
/// notebook is a matter of the blocks' order, which a selection does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Selection {
    /// The selection anchor: where the selection began.
    pub anchor: TextPosition,
    /// The selection head: the end that moves.
    pub head: TextPosition,
}

impl Selection {
    /// The caret at `position`: a selection that begins and ends there.
    #[must_use]
    pub const fn caret(position: TextPosition) -> Self {
        Self {
            anchor: position,
            head: position,
        }
    }

    /// Whether the selection is a caret: its anchor and head are at one text offset of one block, whatever their
    /// affinity.
    #[must_use]
    pub fn is_caret(&self) -> bool {
        self.anchor.is_at(self.head)
    }

    /// The caret's text position, or `None` when the selection is not a caret.
    #[must_use]
    pub fn caret_position(&self) -> Option<TextPosition> {
        self.is_caret().then_some(self.head)
    }
}
