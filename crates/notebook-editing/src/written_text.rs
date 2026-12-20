use notebook_model::{Formats, FragmentBlock, Kind};

/// The part of a block's text that Markdown reads: the text without the whitespace at its ends. Places are bytes from
/// its start.
pub struct WrittenText<'a> {
    block: &'a FragmentBlock,
    text: &'a str,
    start_in_block: usize,
}

impl<'a> WrittenText<'a> {
    pub fn of(block: &'a FragmentBlock) -> Self {
        let from_start = block.text().trim_start();
        Self {
            block,
            text: from_start.trim_end(),
            start_in_block: block.text().len() - from_start.len(),
        }
    }

    pub const fn text(&self) -> &'a str {
        self.text
    }

    pub const fn is_heading(&self) -> bool {
        matches!(self.block.kind(), Kind::LargeHeading | Kind::SmallHeading)
    }

    /// The formats of the character that starts at `place`.
    pub fn formats_at(&self, place: usize) -> Formats {
        let in_block = self.start_in_block + place;
        let spans = self.block.spans();
        spans
            .get(spans.partition_point(|span| span.end.get() <= in_block))
            .filter(|span| span.start.get() <= in_block)
            .map_or(Formats::NONE, |span| span.formats)
    }
}
