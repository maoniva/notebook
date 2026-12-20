use std::error::Error;
use std::fmt;

use crate::block::{check_spans, is_section_break};
use crate::{Block, BlockError, Indent, Kind, Span};

/// One block of a [`Fragment`]: a kind, an indent, text and its spans, with no id and no place in a note.
///
/// Its text holds no NUL character and no line break, and its spans are in the canonical form a [`Block`]'s are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentBlock {
    kind: Kind,
    indent: Indent,
    text: String,
    spans: Vec<Span>,
}

impl FragmentBlock {
    /// Checks the values and builds a fragment block from them.
    ///
    /// # Errors
    ///
    /// Returns an error when the text holds a NUL character or a line break, or the spans are not in canonical
    /// form.
    pub fn new(
        kind: Kind,
        indent: Indent,
        text: String,
        spans: Vec<Span>,
    ) -> Result<Self, BlockError> {
        if let Some(problem) = Block::text_problem(&text) {
            return Err(problem);
        }
        check_spans(&text, &spans)?;
        Ok(Self {
            kind,
            indent,
            text,
            spans,
        })
    }

    /// The whole of `block`'s kind, indent, text and spans.
    #[must_use]
    pub fn of_block(block: &Block) -> Self {
        Self {
            kind: block.kind(),
            indent: block.indent(),
            text: block.text().to_owned(),
            spans: block.spans().to_vec(),
        }
    }

    /// What sort of block it is.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// How deeply it is nested.
    #[must_use]
    pub const fn indent(&self) -> Indent {
        self.indent
    }

    /// Its text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether it is a section break, as [`Block::is_section_break`] says of a block.
    #[must_use]
    pub fn is_section_break(&self) -> bool {
        is_section_break(self.kind, &self.text)
    }

    /// The stretches of its text that carry formats, in order.
    #[must_use]
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }
}

/// A piece of content lifted out of a notebook, which cut, copy and paste carry.
///
/// It is a flat run of whole blocks with part-blocks at the ends, keeping kinds, indents and formats but not the
/// boundaries between notes.
///
/// It holds at least one block. A fragment of one block is text from inside a block; each further block stands for
/// a line break between two blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment(Vec<FragmentBlock>);

/// Why blocks cannot make a [`Fragment`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentError {
    /// There is no block.
    NoBlocks,
}

impl fmt::Display for FragmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBlocks => f.write_str("a fragment holds at least one block"),
        }
    }
}

impl Error for FragmentError {}

impl Fragment {
    /// Builds a fragment of `blocks`, in order.
    ///
    /// # Errors
    ///
    /// Returns an error when there is no block.
    pub fn new(blocks: Vec<FragmentBlock>) -> Result<Self, FragmentError> {
        if blocks.is_empty() {
            Err(FragmentError::NoBlocks)
        } else {
            Ok(Self(blocks))
        }
    }

    /// Its blocks, in order, at least one.
    #[must_use]
    pub fn blocks(&self) -> &[FragmentBlock] {
        &self.0
    }
}
