use std::error::Error;
use std::fmt;

use crate::{BlockId, Indent, NoteId, OrderKey, Span, TextOffset};

/// What sort of block a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Body text.
    Body,
    /// A large heading.
    LargeHeading,
    /// A small heading.
    SmallHeading,
    /// A bullet list item.
    Bullet,
    /// A dash list item, drawn with "–" where a bullet is drawn.
    Dash,
    /// A numbered list item, whose number comes from its place in the list.
    Numbered,
    /// A checkbox list item, and whether it is checked.
    Checkbox {
        /// Whether it is checked.
        checked: bool,
    },
}

impl Kind {
    /// Whether a block of this kind is a list item: a bullet, a dash, a numbered item or a checkbox.
    #[must_use]
    pub const fn is_list_item(self) -> bool {
        matches!(
            self,
            Self::Bullet | Self::Dash | Self::Numbered | Self::Checkbox { .. }
        )
    }

    /// The kind with a checkbox's check mark left out, so that a checked and an unchecked checkbox compare as one
    /// kind.
    #[must_use]
    pub const fn unchecked(self) -> Self {
        match self {
            Self::Checkbox { .. } => Self::Checkbox { checked: false },
            other => other,
        }
    }

    /// The pair of numbers storage and the sync payload keep for the kind: the kind's number, 0 to 6, and whether
    /// a checkbox is checked, 0 or 1, which is 0 for every other kind.
    #[must_use]
    pub const fn stored_numbers(self) -> (u8, u8) {
        match self {
            Self::Body => (0, 0),
            Self::LargeHeading => (1, 0),
            Self::SmallHeading => (2, 0),
            Self::Bullet => (3, 0),
            Self::Numbered => (4, 0),
            Self::Checkbox { checked } => (5, checked as u8),
            Self::Dash => (6, 0),
        }
    }

    /// The kind storage keeps as `kind` and `checked`, or `None` for a pair no kind has.
    #[must_use]
    pub const fn from_stored_numbers(kind: u8, checked: u8) -> Option<Self> {
        match (kind, checked) {
            (0, 0) => Some(Self::Body),
            (1, 0) => Some(Self::LargeHeading),
            (2, 0) => Some(Self::SmallHeading),
            (3, 0) => Some(Self::Bullet),
            (4, 0) => Some(Self::Numbered),
            (5, 0 | 1) => Some(Self::Checkbox {
                checked: checked == 1,
            }),
            (6, 0) => Some(Self::Dash),
            _ => None,
        }
    }
}

const SECTION_BREAK_TEXTS: [&str; 4] = ["***", "...", "•••", "…"];

/// A block, and the note it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteBlock {
    /// The note the block is in.
    pub note: NoteId,
    /// The block.
    pub block: Block,
}

impl NoteBlock {
    /// Where the block `block` is among `blocks`, or `None` when it is not among them.
    #[must_use]
    pub fn place_in(blocks: &[Self], block: BlockId) -> Option<usize> {
        blocks
            .iter()
            .position(|note_block| note_block.block.id() == block)
    }
}

/// The values a [`Block`] is built from, before they are checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockParts {
    /// The block's id.
    pub id: BlockId,
    /// The block's place among the blocks of its note.
    pub order_key: OrderKey,
    /// What sort of block it is.
    pub kind: Kind,
    /// How deeply it is nested.
    pub indent: Indent,
    /// Its text.
    pub text: String,
    /// The stretches of its text that carry formats, in order. Unformatted text has no span.
    pub spans: Vec<Span>,
}

const LINE_BREAKS_OLDER_BUILDS_KEPT: [char; 5] =
    ['\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'];

impl BlockParts {
    /// The same values with a space in place of each line break that a build before the text rule refused every one
    /// of [`Block::LINE_BREAKS`] kept in a block's text: a vertical tab, a form feed, a next line, a line separator
    /// and a paragraph separator. The spans move with the text. A `"\n"` or `"\r"`, which no build kept, stays.
    #[must_use]
    pub fn with_older_line_breaks_as_spaces(self) -> Self {
        if !self.text.contains(LINE_BREAKS_OLDER_BUILDS_KEPT) {
            return self;
        }
        let mut text = String::with_capacity(self.text.len());
        let mut new_offsets = Vec::with_capacity(self.text.len() + 1);
        for (byte, character) in self.text.char_indices() {
            new_offsets.push((byte, TextOffset::end_of(&text)));
            if LINE_BREAKS_OLDER_BUILDS_KEPT.contains(&character) {
                text.push(' ');
            } else {
                text.push(character);
            }
        }
        new_offsets.push((self.text.len(), TextOffset::end_of(&text)));
        let moved = |offset: TextOffset| {
            new_offsets
                .binary_search_by_key(&offset.get(), |(byte, _)| *byte)
                .map_or(offset, |place| new_offsets[place].1)
        };
        let spans = self
            .spans
            .iter()
            .map(|span| Span {
                start: moved(span.start),
                end: moved(span.end),
                formats: span.formats,
            })
            .collect();
        Self {
            text,
            spans,
            ..self
        }
    }
}

/// One paragraph-sized piece of a note: text with a kind, an indent and formats.
///
/// Its text holds no NUL character and no line break.
///
/// A block's spans are in one canonical form: in order and apart, each holding text and at least one format, on
/// character boundaries of the text, with no two touching spans carrying the same formats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block(BlockParts);

/// Why values cannot make a [`Block`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockError {
    /// The text holds a NUL character.
    TextHoldsNul,
    /// The text holds a line break, one of [`Block::LINE_BREAKS`]. A line break in typed text splits a block instead.
    TextHoldsLineBreak,
    /// A span starts before the span ahead of it ends.
    SpansOutOfOrder,
    /// A span starts where it ends.
    SpanIsEmpty,
    /// A span carries no format.
    SpanHasNoFormats,
    /// A span ends past the text, or inside one of its characters.
    SpanOffTheText,
    /// Two spans touch and carry the same formats.
    SpansNotJoined,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TextHoldsNul => "a block's text cannot hold a NUL character",
            Self::TextHoldsLineBreak => "a block's text cannot hold a line break",
            Self::SpansOutOfOrder => "a block's spans must be in order and apart",
            Self::SpanIsEmpty => "a span must hold some text",
            Self::SpanHasNoFormats => "a span must carry a format",
            Self::SpanOffTheText => "a span must lie on character boundaries of its block's text",
            Self::SpansNotJoined => "touching spans with the same formats must be one span",
        })
    }
}

impl Error for BlockError {}

impl Block {
    /// The characters at which a line must break, as Unicode line breaking says: a line feed, a carriage return, a
    /// vertical tab, a form feed, a next line, a line separator and a paragraph separator. A block's text holds none
    /// of them.
    pub const LINE_BREAKS: [char; 7] = [
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ];

    /// Checks `parts` and builds a block from them.
    ///
    /// # Errors
    ///
    /// Returns an error when the text holds a NUL character or a line break, or the spans are not in canonical
    /// form.
    pub fn new(parts: BlockParts) -> Result<Self, BlockError> {
        if let Some(problem) = Self::text_problem(&parts.text) {
            return Err(problem);
        }
        check_spans(&parts.text, &parts.spans)?;
        Ok(Self(parts))
    }

    /// Why a block's text cannot hold `text`, or `None` when it can: a block's text holds no NUL character and no
    /// line break.
    #[must_use]
    pub fn text_problem(text: &str) -> Option<BlockError> {
        if text.contains('\0') {
            Some(BlockError::TextHoldsNul)
        } else if text.contains(Self::LINE_BREAKS) {
            Some(BlockError::TextHoldsLineBreak)
        } else {
            None
        }
    }

    /// The block's id.
    #[must_use]
    pub const fn id(&self) -> BlockId {
        self.0.id
    }

    /// The block's place among the blocks of its note.
    #[must_use]
    pub const fn order_key(&self) -> &OrderKey {
        &self.0.order_key
    }

    /// What sort of block it is.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.0.kind
    }

    /// How deeply it is nested.
    #[must_use]
    pub const fn indent(&self) -> Indent {
        self.0.indent
    }

    /// Its text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0.text
    }

    /// Whether its text holds nothing but whitespace, as every block of a blank note does.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.0.text.chars().all(char::is_whitespace)
    }

    /// The stretches of its text that carry formats, in order.
    #[must_use]
    pub fn spans(&self) -> &[Span] {
        &self.0.spans
    }

    /// Whether the block is a section break: a body block whose entire text is `***`, `...`, `•••` or `…`.
    #[must_use]
    pub fn is_section_break(&self) -> bool {
        is_section_break(self.0.kind, &self.0.text)
    }

    /// The same block under the id `id`: its order key, kind, indent, text and spans as they are.
    #[must_use]
    pub const fn with_id(mut self, id: BlockId) -> Self {
        self.0.id = id;
        self
    }

    /// The same block at the order key `order_key`: its id, kind, indent, text and spans as they are.
    #[must_use]
    pub fn with_order_key(mut self, order_key: OrderKey) -> Self {
        self.0.order_key = order_key;
        self
    }

    /// The values the block was built from.
    #[must_use]
    pub fn into_parts(self) -> BlockParts {
        self.0
    }
}

pub fn is_section_break(kind: Kind, text: &str) -> bool {
    kind == Kind::Body && SECTION_BREAK_TEXTS.contains(&text)
}

pub fn check_spans(text: &str, spans: &[Span]) -> Result<(), BlockError> {
    for span in spans {
        check_span(text, span)?;
    }
    for pair in spans.windows(2) {
        let [ahead, behind] = pair else { continue };
        if behind.start < ahead.end {
            return Err(BlockError::SpansOutOfOrder);
        }
        let touching = behind.start == ahead.end;
        if touching && behind.formats == ahead.formats {
            return Err(BlockError::SpansNotJoined);
        }
    }
    Ok(())
}

fn check_span(text: &str, span: &Span) -> Result<(), BlockError> {
    if span.formats.is_none() {
        return Err(BlockError::SpanHasNoFormats);
    }
    if span.end <= span.start {
        return Err(BlockError::SpanIsEmpty);
    }
    let on_text = |byte: usize| text.is_char_boundary(byte);
    if on_text(span.start.get()) && on_text(span.end.get()) {
        Ok(())
    } else {
        Err(BlockError::SpanOffTheText)
    }
}
