use notebook_editing::Edit;
use notebook_model::{Formats, NoteBlock, Selection, TextPosition};

/// The edit a format action makes over `selection`.
///
/// It sets `format` over the selection, or clears it there when every character of the selection already has it.
/// `blocks` are the loaded blocks, in notebook order.
///
/// Gives `None` at a caret, over a selection that holds no character, and when a selection end's block is not among
/// `blocks`.
#[must_use]
pub fn format_toggled(blocks: &[NoteBlock], selection: Selection, format: Formats) -> Option<Edit> {
    let place = |position: TextPosition| {
        blocks
            .iter()
            .position(|note_block| note_block.block.id() == position.block)
            .map(|place| (place, position.text_offset.get()))
    };
    let (one, other) = (place(selection.anchor)?, place(selection.head)?);
    let (start, end) = (one.min(other), one.max(other));
    let mut holds_a_character = false;
    let mut every_character_has_it = true;
    for (place, note_block) in blocks.iter().enumerate().take(end.0 + 1).skip(start.0) {
        let block = &note_block.block;
        let from = if place == start.0 { start.1 } else { 0 };
        let to = if place == end.0 {
            end.1
        } else {
            block.text().len()
        };
        if from == to {
            continue;
        }
        holds_a_character = true;
        let mut covered = from;
        for span in block.spans() {
            let (span_start, span_end) = (span.start.get(), span.end.get());
            if span_end <= covered || !span.formats.contains(format) {
                continue;
            }
            if span_start > covered {
                break;
            }
            covered = span_end;
        }
        every_character_has_it &= covered >= to;
    }
    holds_a_character.then_some(Edit::SetFormat {
        start: selection.anchor,
        end: selection.head,
        format,
        on: !every_character_has_it,
    })
}

const EVERY_FORMAT: [Formats; 5] = [
    Formats::BOLD,
    Formats::ITALIC,
    Formats::UNDERLINE,
    Formats::STRIKETHROUGH,
    Formats::HIGHLIGHT,
];

/// The formats every character of `selection` has, which a format action would clear there.
///
/// `blocks` are the loaded blocks, in notebook order. Gives no format at a caret, over a selection that holds no
/// character, and when a selection end's block is not among `blocks`.
#[must_use]
pub fn formats_throughout(blocks: &[NoteBlock], selection: Selection) -> Formats {
    EVERY_FORMAT
        .into_iter()
        .filter(|&format| {
            matches!(
                format_toggled(blocks, selection, format),
                Some(Edit::SetFormat { on: false, .. })
            )
        })
        .fold(Formats::NONE, Formats::with)
}
