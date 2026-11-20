use host_contract::{InputOffset, InputRange};
use notebook_model::{BlockId, TextOffset, TextPosition};

/// The input text the platform's text input sees: the texts of blocks next to each other in notebook order, joined
/// by `"\n"`, across notes too, with the map between its offsets and text positions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputText {
    text: String,
    block_starts: Vec<(BlockId, usize)>,
}

impl InputText {
    /// The input text of `blocks`, each a block and its text, in notebook order.
    pub fn new<'a>(blocks: impl IntoIterator<Item = (BlockId, &'a str)>) -> Self {
        let mut input_text = Self::default();
        for (block, text) in blocks {
            if !input_text.block_starts.is_empty() {
                input_text.text.push('\n');
            }
            input_text.block_starts.push((block, input_text.text.len()));
            input_text.text.push_str(text);
        }
        input_text
    }

    /// The whole input text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the input text ends.
    #[must_use]
    pub const fn end(&self) -> InputOffset {
        InputOffset(self.text.len())
    }

    /// The blocks, in order.
    pub fn blocks(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.block_starts.iter().map(|(block, _)| *block)
    }

    /// The offset of `position`, or `None` when its block is not in the input text.
    #[must_use]
    pub fn input_offset(&self, position: TextPosition) -> Option<InputOffset> {
        let (_, start) = self
            .block_starts
            .iter()
            .find(|(block, _)| *block == position.block)?;
        Some(InputOffset(start + position.text_offset.get()))
    }

    /// The range a block's text takes, or `None` when the block is not in the input text.
    #[must_use]
    pub fn block_range(&self, block: BlockId) -> Option<InputRange> {
        let index = self
            .block_starts
            .iter()
            .position(|(started, _)| *started == block)?;
        let start = self.block_starts[index].1;
        let end = self
            .block_starts
            .get(index + 1)
            .map_or(self.text.len(), |(_, next_start)| next_start - 1);
        Some(InputRange {
            start: InputOffset(start),
            end: InputOffset(end),
        })
    }

    /// The text position at `offset`, moved back to the start of a character it falls inside, and to the end when
    /// it lies beyond it. The offset of a `"\n"` is the end of the block before it. `None` when there is no block.
    #[must_use]
    pub fn text_position(&self, offset: InputOffset) -> Option<TextPosition> {
        let mut byte = offset.0.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        let index = self
            .block_starts
            .iter()
            .rposition(|(_, start)| *start <= byte)?;
        let (block, start) = self.block_starts[index];
        let range = self.block_range(block)?;
        let text = &self.text[start..range.end.0];
        let in_block = (byte - start).min(text.len());
        Some(TextPosition {
            block,
            text_offset: TextOffset::new(text, in_block).ok()?,
        })
    }
}
