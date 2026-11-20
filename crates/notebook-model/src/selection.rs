use crate::{Block, BlockId, TextOffset};

/// A place in a notebook's text: a block and a text offset in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextPosition {
    /// The block.
    pub block: BlockId,
    /// The place in the block's text.
    pub text_offset: TextOffset,
}

impl TextPosition {
    /// The start of the text of the block `block`.
    #[must_use]
    pub const fn start_of(block: BlockId) -> Self {
        Self {
            block,
            text_offset: TextOffset::START,
        }
    }

    /// The end of the text of `block`.
    #[must_use]
    pub fn end_of(block: &Block) -> Self {
        Self {
            block: block.id(),
            text_offset: TextOffset::end_of(block.text()),
        }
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

    /// Whether the selection is a caret: its anchor and head are one text position.
    #[must_use]
    pub fn is_caret(&self) -> bool {
        self.anchor == self.head
    }

    /// The caret's text position, or `None` when the selection is not a caret.
    #[must_use]
    pub fn caret_position(&self) -> Option<TextPosition> {
        self.is_caret().then_some(self.head)
    }
}
