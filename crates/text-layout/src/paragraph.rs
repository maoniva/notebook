use std::collections::HashMap;
use std::ops::Range;

use drawing::{Colour, DisplayItem, DisplayList, FontData, Glyph, GlyphRun};
use geometry::Point;
use parley::PositionedLayoutItem;

/// Everything outside a paragraph's text that changes where its lines break and how tall it is, apart from the
/// fonts, which [`crate::Fonts`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextLayoutEnvironment {
    /// The width given to text, in whole pixels.
    pub text_width: u16,
    /// The text size, in whole pixels.
    pub text_size: u16,
}

impl TextLayoutEnvironment {
    /// The height of every line: one and a half times the text size, rounded up to a whole pixel.
    #[must_use]
    pub fn line_height(self) -> u16 {
        u16::try_from((u32::from(self.text_size) * 3).div_ceil(2)).unwrap_or(u16::MAX)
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

/// A paragraph laid out in a text layout environment: its lines, and the glyphs that draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLayout {
    lines: Vec<LineLayout>,
    glyph_runs: Vec<GlyphRun>,
}

type FontDataByBlob = HashMap<(u64, u32), FontData>;

impl ParagraphLayout {
    pub(crate) fn from_parley(
        layout: &parley::Layout<()>,
        environment: TextLayoutEnvironment,
        font_data_by_blob: &FontDataByBlob,
    ) -> Self {
        let line_height = u32::from(environment.line_height());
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
        let glyph_runs = layout
            .lines()
            .flat_map(|line| line.items())
            .filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(glyph_run) => {
                    glyph_run_of(&glyph_run, font_data_by_blob)
                }
                PositionedLayoutItem::InlineBox(_) => None,
            })
            .collect();
        Self { lines, glyph_runs }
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

    /// Adds the paragraph's glyphs to a display list, in one colour, with the paragraph's top left corner at
    /// `origin`.
    pub fn draw(&self, origin: Point, colour: Colour, display_list: &mut DisplayList) {
        for glyph_run in &self.glyph_runs {
            display_list.push(DisplayItem::GlyphRun(GlyphRun {
                origin,
                colour,
                ..glyph_run.clone()
            }));
        }
    }
}

fn glyph_run_of(
    glyph_run: &parley::GlyphRun<'_, ()>,
    font_data_by_blob: &FontDataByBlob,
) -> Option<GlyphRun> {
    let run = glyph_run.run();
    let font = run.font();
    let font_data = font_data_by_blob.get(&(font.data.id(), font.index))?;
    Some(GlyphRun {
        font: font_data.clone(),
        font_size: run.font_size(),
        normalized_coords: run
            .normalized_coords()
            .iter()
            .map(|coord| coord.to_bits())
            .collect(),
        colour: Colour::BLACK,
        origin: Point::default(),
        glyphs: glyph_run
            .positioned_glyphs()
            .map(|glyph| Glyph {
                id: glyph.id,
                place: Point::new(glyph.x, glyph.y),
            })
            .collect(),
    })
}
