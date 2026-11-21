use host_contract::{InputOffset, TextDirection, TextUnit};
use text_layout::CaretOffset;

use crate::{CaretBlock, InputText};

/// The boundaries of the units of an input text, as the platform's text input asks for them: characters, words and
/// lines from the blocks' layouts, and a block for a sentence or a paragraph.
#[derive(Clone, Copy, Debug)]
pub struct UnitBoundaries<'a> {
    /// The input text.
    pub input: &'a InputText,
    /// The blocks of the input text, with their layouts.
    pub blocks: &'a [CaretBlock<'a>],
}

impl UnitBoundaries<'_> {
    /// The offset of the next boundary of `unit` from `offset` in `direction`, or `None` at the end of the input
    /// text that way. Where a block has no boundary of the unit left that way, it is the offset one character on,
    /// across the line break to the next block.
    #[must_use]
    pub fn boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        let forward = direction == TextDirection::Forward;
        if unit == TextUnit::Document {
            return match direction {
                TextDirection::Forward => (offset < self.input.end()).then(|| self.input.end()),
                TextDirection::Backward => (offset.0 > 0).then_some(InputOffset(0)),
            };
        }
        let position = self.input.text_position(offset)?;
        let here = self
            .blocks
            .iter()
            .find(|caret_block| caret_block.block == position.block)?;
        let block_start = self.input.block_range(here.block)?.start.0;
        let in_block = position.text_offset.get();
        let end = here.text.len();
        let paragraph = here.layout;
        let within = match (unit, forward) {
            (TextUnit::Character, true) => paragraph.character_after(in_block),
            (TextUnit::Character, false) => paragraph.character_before(in_block),
            (TextUnit::Word, true) => {
                (in_block < end).then(|| paragraph.word_end_after(in_block).unwrap_or(end))
            }
            (TextUnit::Word, false) => {
                (in_block > 0).then(|| paragraph.word_start_before(in_block).unwrap_or(0))
            }
            (TextUnit::Line, true) => {
                Some(paragraph.line_end(CaretOffset::after(in_block)).text_offset)
                    .filter(|line_end| *line_end > in_block)
                    .or_else(|| {
                        paragraph
                            .character_after(in_block)
                            .map(|next| paragraph.line_end(CaretOffset::after(next)).text_offset)
                    })
            }
            (TextUnit::Line, false) => Some(paragraph.line_start(CaretOffset::after(in_block)))
                .filter(|line_start| *line_start < in_block)
                .or_else(|| {
                    paragraph
                        .character_before(in_block)
                        .map(|before| paragraph.line_start(CaretOffset::after(before)))
                }),
            (TextUnit::Sentence | TextUnit::Paragraph | TextUnit::Document, true) => {
                (in_block < end).then_some(end)
            }
            (TextUnit::Sentence | TextUnit::Paragraph | TextUnit::Document, false) => {
                (in_block > 0).then_some(0)
            }
        };
        if let Some(byte) = within {
            return Some(InputOffset(block_start + byte));
        }
        match direction {
            TextDirection::Forward => {
                (offset < self.input.end()).then(|| InputOffset(offset.0 + 1))
            }
            TextDirection::Backward => offset.0.checked_sub(1).map(InputOffset),
        }
    }
}
