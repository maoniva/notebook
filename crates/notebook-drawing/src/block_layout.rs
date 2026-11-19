use drawing::{Colour, DisplayList};
use geometry::Point;
use notebook_model::Block;
use text_layout::{Fonts, ParagraphLayout, TextLayoutEnvironment};

/// How far each step of indent moves a block's text to the right, in pixels.
pub const INDENT_STEP: u16 = 24;

/// The space below each block's text, which is part of the block's height, in pixels.
pub const BLOCK_SPACING: u32 = 8;

/// A block laid out in a text layout environment.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    paragraph: ParagraphLayout,
    indent_width: u16,
}

impl BlockLayout {
    /// The block's height: its lines and the spacing below them, in whole pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.paragraph.height() + BLOCK_SPACING
    }

    /// The block's text as laid out.
    #[must_use]
    pub const fn paragraph(&self) -> &ParagraphLayout {
        &self.paragraph
    }

    /// How far the block's text sits right of the text's left edge, for its indent.
    #[must_use]
    pub const fn indent_width(&self) -> u16 {
        self.indent_width
    }

    pub(crate) fn draw(&self, text_left: Point, colour: Colour, display_list: &mut DisplayList) {
        let origin = Point::new(text_left.x + f32::from(self.indent_width), text_left.y);
        self.paragraph.draw(origin, colour, display_list);
    }
}

/// Lays out a block's text in `environment`, moved right and narrowed by its indent.
///
/// An indent never takes more than half the width given to text.
pub fn lay_out_block(
    fonts: &mut Fonts,
    block: &Block,
    environment: TextLayoutEnvironment,
) -> BlockLayout {
    let indent_width =
        (INDENT_STEP * u16::from(block.indent().get())).min(environment.text_width / 2);
    let paragraph = fonts.lay_out_paragraph(
        block.text(),
        TextLayoutEnvironment {
            text_width: environment.text_width - indent_width,
            ..environment
        },
    );
    BlockLayout {
        paragraph,
        indent_width,
    }
}

/// An estimate of a note height from how many blocks the note holds and how many bytes their texts take, for a
/// note none of whose blocks is laid out.
///
/// It counts a line for each block and a line for each width of text, taking a character to be half the text size
/// wide.
#[must_use]
pub fn estimated_note_height(
    block_count: u64,
    text_bytes: u64,
    environment: TextLayoutEnvironment,
) -> u32 {
    let bytes_per_line =
        (u64::from(environment.text_width) * 2 / u64::from(environment.text_size.max(1))).max(1);
    let lines = block_count + text_bytes / bytes_per_line;
    let height =
        lines * u64::from(environment.line_height()) + block_count * u64::from(BLOCK_SPACING);
    u32::try_from(height).unwrap_or(u32::MAX)
}
