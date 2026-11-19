use std::ops::Range;

/// Everything outside a paragraph's text that changes where its lines break and how tall it is, apart from the
/// fonts, which [`crate::Fonts`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextLayoutEnvironment {
    /// The width given to text, in whole pixels.
    pub text_width: u32,
    /// The text size, in whole pixels.
    pub text_size: u32,
}

impl TextLayoutEnvironment {
    /// The height of every line: one and a half times the text size, rounded up to a whole pixel.
    #[must_use]
    pub const fn line_height(self) -> u32 {
        (self.text_size * 3).div_ceil(2)
    }
}

/// One line of a laid out paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct LineLayout {
    /// The text the line holds, as UTF-8 byte offsets into the paragraph's text.
    pub text_range: Range<usize>,
    /// How far the line's top is below the paragraph's top, in pixels.
    pub top: u32,
    /// The line's height, in pixels.
    pub height: u32,
    /// How far the line's baseline is below the paragraph's top.
    pub baseline: f32,
}

/// A paragraph laid out in a text layout environment.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLayout {
    lines: Vec<LineLayout>,
}

impl ParagraphLayout {
    pub(crate) fn from_parley(layout: &parley::Layout<()>, environment: TextLayoutEnvironment) -> Self {
        let line_height = environment.line_height();
        let lines = layout
            .lines()
            .zip(0..)
            .map(|(line, index)| LineLayout {
                text_range: line.text_range(),
                top: index * line_height,
                height: line_height,
                baseline: line.metrics().baseline,
            })
            .collect();
        Self { lines }
    }

    /// The paragraph's lines, from top to bottom.
    #[must_use]
    pub fn lines(&self) -> &[LineLayout] {
        &self.lines
    }

    /// The paragraph's height: the heights of its lines added up.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.lines.iter().map(|line| line.height).sum()
    }
}
