use host_contract::{InputOffset, TextDirection, TextUnit};
use notebook_editor::{CaretBlock, InputText};

pub fn unit_boundary(
    input: &InputText,
    blocks: &[CaretBlock<'_>],
    offset: InputOffset,
    (unit, direction): (TextUnit, TextDirection),
) -> Option<InputOffset> {
    let forward = direction == TextDirection::Forward;
    if unit == TextUnit::Document {
        return match direction {
            TextDirection::Forward => (offset < input.end()).then(|| input.end()),
            TextDirection::Backward => (offset.0 > 0).then_some(InputOffset(0)),
        };
    }
    let position = input.text_position(offset)?;
    let here = blocks
        .iter()
        .find(|caret_block| caret_block.block == position.block)?;
    let block_start = input.block_range(here.block)?.start.0;
    let in_block = position.offset.get();
    let end = here.text.len();
    let paragraph = here.paragraph;
    let within = match (unit, forward) {
        (TextUnit::Character, true) => paragraph.character_after(in_block),
        (TextUnit::Character, false) => paragraph.character_before(in_block),
        (TextUnit::Word, true) => {
            (in_block < end).then(|| paragraph.word_end_after(in_block).unwrap_or(end))
        }
        (TextUnit::Word, false) => {
            (in_block > 0).then(|| paragraph.word_start_before(in_block).unwrap_or(0))
        }
        (TextUnit::Line, true) => Some(paragraph.line_end(in_block))
            .filter(|line_end| *line_end > in_block)
            .or_else(|| {
                paragraph
                    .character_after(in_block)
                    .map(|next| paragraph.line_end(next))
            }),
        (TextUnit::Line, false) => Some(paragraph.line_start(in_block))
            .filter(|line_start| *line_start < in_block)
            .or_else(|| {
                paragraph
                    .character_before(in_block)
                    .map(|before| paragraph.line_start(before))
            }),
        (_, true) => (in_block < end).then_some(end),
        (_, false) => (in_block > 0).then_some(0),
    };
    if let Some(byte) = within {
        return Some(InputOffset(block_start + byte));
    }
    match direction {
        TextDirection::Forward => (offset < input.end()).then(|| InputOffset(offset.0 + 1)),
        TextDirection::Backward => offset.0.checked_sub(1).map(InputOffset),
    }
}
