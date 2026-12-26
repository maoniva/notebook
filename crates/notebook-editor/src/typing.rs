use notebook_editing::Edit;
use notebook_model::{Block, Formats, Kind, Span, TextOffset, TextSelection};

use crate::actions::CaretMovement;
use crate::caret_movement::{CaretBlock, caret_offset_of};

/// One piece of text typed or replaced through the text input document: text for one block, or a line break between
/// two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedPiece {
    /// Text with no line break, to replace the selection with.
    Text(String),
    /// A line break, which splits the block.
    LineBreak,
}

/// The pieces `text` makes when it is typed: `"\r\n"` and each of [`Block::LINE_BREAKS`] are one line break, and the
/// control characters other than a tab, which have nothing to show, are left out.
#[must_use]
pub fn typed_pieces(text: &str) -> Vec<TypedPiece> {
    let joined_line_breaks = text.replace("\r\n", "\n");
    let mut pieces = Vec::new();
    for (place, line) in joined_line_breaks.split(Block::LINE_BREAKS).enumerate() {
        if place > 0 {
            pieces.push(TypedPiece::LineBreak);
        }
        let shown: String = line
            .chars()
            .filter(|character| !character.is_control() || *character == '\t')
            .collect();
        if !shown.is_empty() {
            pieces.push(TypedPiece::Text(shown));
        }
    }
    pieces
}

/// The formats the next typed character takes at `offset` in `block`: those of the character before it, or at the
/// block's start those of the character after it, always without highlight.
#[must_use]
pub fn typing_formats(block: &Block, offset: TextOffset) -> Formats {
    let byte = offset.get();
    let covers = |span: &&Span| {
        if byte == 0 {
            span.start.get() == 0
        } else {
            span.start.get() < byte && byte <= span.end.get()
        }
    };
    block
        .spans()
        .iter()
        .find(covers)
        .map_or(Formats::NONE, |span| span.formats)
        .without(Formats::HIGHLIGHT)
}

/// The formats of the character of `block` that starts at `offset`, or none at the block's end.
pub fn formats_of_character_at(block: &Block, offset: TextOffset) -> Formats {
    block
        .spans()
        .iter()
        .find(|span| (span.start.get()..span.end.get()).contains(&offset.get()))
        .map_or(Formats::NONE, |span| span.formats)
}

/// The edit that deleting towards `movement` makes, over `blocks`, the loaded blocks in notebook order, where
/// `head_kind` is the kind of the selection head's block.
///
/// A selection inside one block is deleted. At a caret, the text from it to where `movement` would take it within
/// the block is deleted: by a character, by a word, or back to the start of the line as laid out that the caret is
/// drawn on. At a block's start, deleting backwards by a character or a word makes a list item a body block and joins
/// any other block to the one before; at a block's end, deleting forwards joins the next block to it. Gives `None`
/// for a movement up, down or to the line end, for a selection across blocks, at the ends of the blocks, and for
/// deleting to the line start at a line's start.
#[must_use]
pub fn deletion(
    blocks: &[CaretBlock<'_>],
    selection: TextSelection,
    movement: CaretMovement,
    head_kind: Kind,
) -> Option<Edit> {
    let index = blocks
        .iter()
        .position(|caret_block| caret_block.block == selection.head.block)?;
    let here = blocks[index];
    if !selection.is_caret() {
        if selection.anchor.block != here.block {
            return None;
        }
        let (start, end) = ordered(selection.anchor.text_offset, selection.head.text_offset);
        return Some(deleted_text(here, start.get(), end.get()));
    }
    let offset = selection.head.text_offset.get();
    let end = here.text.len();
    let paragraph = here.layout;
    let towards_start = match movement {
        CaretMovement::LineStart => {
            let start = paragraph.line_start(caret_offset_of(selection.head));
            return (start < offset).then(|| deleted_text(here, start, offset));
        }
        CaretMovement::Left => paragraph.character_before(offset),
        CaretMovement::WordLeft => {
            (offset > 0).then(|| paragraph.word_start_before(offset).unwrap_or(0))
        }
        CaretMovement::Right | CaretMovement::WordRight => None,
        CaretMovement::Up | CaretMovement::Down | CaretMovement::LineEnd => {
            return None;
        }
    };
    let towards_end = match movement {
        CaretMovement::Right => paragraph.character_after(offset),
        CaretMovement::WordRight => {
            (offset < end).then(|| paragraph.word_end_after(offset).unwrap_or(end))
        }
        _ => None,
    };
    let backwards = matches!(movement, CaretMovement::Left | CaretMovement::WordLeft);
    match (towards_start, towards_end) {
        (Some(start), _) => Some(deleted_text(here, start, offset)),
        (_, Some(to)) => Some(deleted_text(here, offset, to)),
        _ if backwards && offset == 0 => Some(if head_kind.is_list_item() {
            Edit::SetKind {
                first: here.block,
                last: here.block,
                kind: Kind::Body,
            }
        } else {
            Edit::JoinBlock { block: here.block }
        }),
        _ if !backwards && offset == end => Some(Edit::JoinBlock {
            block: blocks.get(index + 1)?.block,
        }),
        _ => None,
    }
}

fn deleted_text(caret_block: CaretBlock<'_>, start: usize, end: usize) -> Edit {
    let offset = |byte| {
        TextOffset::new(caret_block.text, byte).expect("a caret stop is a character boundary")
    };
    Edit::ReplaceText {
        block: caret_block.block,
        start: offset(start),
        end: offset(end),
        text: String::new(),
        formats: Formats::NONE,
    }
}

fn ordered(one: TextOffset, other: TextOffset) -> (TextOffset, TextOffset) {
    if one <= other {
        (one, other)
    } else {
        (other, one)
    }
}
