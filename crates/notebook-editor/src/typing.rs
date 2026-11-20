use notebook_editing::Edit;
use notebook_model::{Block, Formats, Kind, Selection, Span, TextOffset};

use crate::actions::CaretMovement;
use crate::caret_movement::CaretBlock;

/// One piece of text typed or replaced through the text input document: text for one block, or a line break between
/// two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedPiece {
    /// Text with no line break, to replace the selection with.
    Text(String),
    /// A line break, which splits the block.
    LineBreak,
}

/// The pieces `text` makes when it is typed: `"\r\n"`, `"\r"` and `"\n"` are each one line break, and the control
/// characters other than a tab, which have nothing to show, are left out.
#[must_use]
pub fn typed_pieces(text: &str) -> Vec<TypedPiece> {
    let joined_line_breaks = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut pieces = Vec::new();
    for (place, line) in joined_line_breaks.split('\n').enumerate() {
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

/// The edit that deleting towards `movement` makes, over `blocks`, the loaded blocks in notebook order, where
/// `head_kind` is the kind of the selection head's block.
///
/// A selection inside one block is deleted. At a caret, the text from it to where `movement` would take it within
/// the block is deleted. At a block's start, deleting backwards makes a list item a body block and joins any other
/// block to the one before; at a block's end, deleting forwards joins the next block to it. Gives `None` for a
/// movement other than by a character or a word, for a selection across blocks, and at the ends of the blocks.
#[must_use]
pub fn deletion(
    blocks: &[CaretBlock<'_>],
    selection: Selection,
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
    let paragraph = here.paragraph;
    let towards_start = match movement {
        CaretMovement::Left => paragraph.character_before(offset),
        CaretMovement::WordLeft => {
            (offset > 0).then(|| paragraph.word_start_before(offset).unwrap_or(0))
        }
        CaretMovement::Right | CaretMovement::WordRight => None,
        CaretMovement::Up
        | CaretMovement::Down
        | CaretMovement::LineStart
        | CaretMovement::LineEnd => {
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
        _ if backwards && offset == 0 => Some(if is_list_item(head_kind) {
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

const fn is_list_item(kind: Kind) -> bool {
    matches!(kind, Kind::Bullet | Kind::Numbered | Kind::Checkbox { .. })
}
