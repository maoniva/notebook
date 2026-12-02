use std::collections::HashMap;
use std::ops::Range;

use drawing::{Colour, DisplayItem, DisplayList, FontData, Glyph, GlyphRun};
use geometry::{Point, Rect, Size, pixels_from_whole_u32};
use parley::PositionedLayoutItem;

use crate::caret::{CaretStop, caret_stops_of_line};
use crate::emoji_sizing::SizedEmojiFont;
use crate::style::TextColours;
use crate::words::word_boundaries_of_line;

/// Everything outside a paragraph's text that changes where its lines break and how tall it is, apart from the
/// fonts, which [`crate::Fonts`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextLayoutEnvironment {
    /// The width given to text, in whole pixels.
    pub text_width: u16,
    /// The text size, in whole pixels.
    pub text_size: u16,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecorationKind {
    Highlight,
    Underline,
    Strikethrough,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Decoration {
    kind: DecorationKind,
    rect: Rect,
}

/// The brush parley carries through a layout for each stretch of text: whether it is highlighted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Highlighted(pub bool);

/// A paragraph laid out in a text layout environment: its lines, and the glyphs and decorations that draw it.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphLayout {
    lines: Vec<LineLayout>,
    width: f32,
    glyph_runs: Vec<GlyphRun>,
    decorations: Vec<Decoration>,
    pub(crate) caret_stops: Vec<Vec<CaretStop>>,
    pub(crate) word_boundaries: Vec<usize>,
    pub(crate) words: Vec<Range<usize>>,
    pub(crate) broken_inside_a_word: Vec<bool>,
}

type FontDataByBlob = HashMap<(u64, u32), FontData>;

pub type EmojiBlob<'a> = Option<(u64, &'a SizedEmojiFont)>;

impl ParagraphLayout {
    pub(crate) fn from_parley(
        layout: &parley::Layout<Highlighted>,
        line_height: u16,
        font_data_by_blob: &FontDataByBlob,
        emoji: EmojiBlob<'_>,
    ) -> Self {
        let line_height = u32::from(line_height);
        let mut paragraph = Self {
            lines: Vec::new(),
            width: 0.0,
            glyph_runs: Vec::new(),
            decorations: Vec::new(),
            caret_stops: Vec::new(),
            word_boundaries: Vec::new(),
            words: Vec::new(),
            broken_inside_a_word: Vec::new(),
        };
        for (line, index) in layout.lines().zip(0..) {
            let top = index * line_height;
            paragraph.lines.push(LineLayout {
                text_range: line.text_range(),
                top,
                height: line_height,
                baseline: line.metrics().baseline,
            });
            paragraph.width = paragraph.width.max(line.metrics().advance);
            paragraph.caret_stops.push(caret_stops_of_line(&line));
            paragraph
                .word_boundaries
                .extend(word_boundaries_of_line(&line));
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                paragraph.add_decorations(&glyph_run, top, line_height);
                paragraph
                    .glyph_runs
                    .extend(glyph_run_of(&glyph_run, font_data_by_blob, emoji));
            }
        }
        paragraph
    }

    fn add_decorations(
        &mut self,
        glyph_run: &parley::GlyphRun<'_, Highlighted>,
        line_top: u32,
        line_height: u32,
    ) {
        let style = glyph_run.style();
        let metrics = glyph_run.run().font_metrics();
        let (left, width) = (glyph_run.offset(), glyph_run.advance());
        if style.brush.0 {
            self.decorations.push(Decoration {
                kind: DecorationKind::Highlight,
                rect: Rect::new(
                    Point::new(left, pixels_from_whole_u32(line_top)),
                    Size::new(width, pixels_from_whole_u32(line_height)),
                ),
            });
        }
        let line_across = |offset: f32, size: f32| {
            Rect::new(
                Point::new(left, (glyph_run.baseline() - offset).round()),
                Size::new(width, size.round().max(1.0)),
            )
        };
        if style.underline.is_some() {
            self.decorations.push(Decoration {
                kind: DecorationKind::Underline,
                rect: line_across(metrics.underline_offset, metrics.underline_size),
            });
        }
        if style.strikethrough.is_some() {
            self.decorations.push(Decoration {
                kind: DecorationKind::Strikethrough,
                rect: line_across(metrics.strikethrough_offset, metrics.strikethrough_size),
            });
        }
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

    /// How wide the paragraph's longest line is, in pixels.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    /// Adds the paragraph to a display list with its top left corner at `origin`: the highlights first, then the
    /// glyphs, then the underlines and strikethroughs over them.
    pub fn draw(&self, origin: Point, colours: TextColours, display_list: &mut DisplayList) {
        self.draw_highlights(origin, colours, display_list);
        self.draw_over_highlights(origin, colours, display_list);
    }

    /// Adds the paragraph's highlights alone to a display list, as [`ParagraphLayout::draw`] draws them first, so
    /// that something can be drawn between them and the glyphs.
    pub fn draw_highlights(
        &self,
        origin: Point,
        colours: TextColours,
        display_list: &mut DisplayList,
    ) {
        for rect in self.decoration_rects(origin, true) {
            display_list.push(DisplayItem::FillRect {
                rect,
                colour: colours.highlight,
            });
        }
    }

    /// Adds what [`ParagraphLayout::draw`] draws over the highlights to a display list: the glyphs, then the
    /// underlines and strikethroughs.
    pub fn draw_over_highlights(
        &self,
        origin: Point,
        colours: TextColours,
        display_list: &mut DisplayList,
    ) {
        for glyph_run in &self.glyph_runs {
            display_list.push(DisplayItem::GlyphRun(GlyphRun {
                origin,
                colour: colours.ink,
                ..glyph_run.clone()
            }));
        }
        for rect in self.decoration_rects(origin, false) {
            display_list.push(DisplayItem::FillRect {
                rect,
                colour: colours.ink,
            });
        }
    }

    fn decoration_rects(&self, origin: Point, highlights: bool) -> impl Iterator<Item = Rect> {
        self.decorations
            .iter()
            .filter(move |decoration| (decoration.kind == DecorationKind::Highlight) == highlights)
            .map(move |decoration| {
                Rect::new(
                    Point::new(
                        origin.x + decoration.rect.origin.x,
                        origin.y + decoration.rect.origin.y,
                    ),
                    decoration.rect.size,
                )
            })
    }
}

fn glyph_run_of(
    glyph_run: &parley::GlyphRun<'_, Highlighted>,
    font_data_by_blob: &FontDataByBlob,
    emoji: EmojiBlob<'_>,
) -> Option<GlyphRun> {
    let run = glyph_run.run();
    let font = run.font();
    let font_data = font_data_by_blob.get(&(font.data.id(), font.index))?;
    let core_text_emoji = emoji
        .filter(|(blob_id, _)| *blob_id == font.data.id() && font.index == 0)
        .and_then(|(_, sized)| sized.core_text_emoji(run.font_size(), 0.0));
    let (font_size, shift_right, shift_down) = core_text_emoji.map_or_else(
        || (run.font_size(), 0.0, 0.0),
        |emoji| {
            (
                emoji.drawn_size,
                emoji.glyph_shift_right,
                emoji.glyph_shift_down,
            )
        },
    );
    Some(GlyphRun {
        font: font_data.clone(),
        font_size,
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
                place: Point::new(glyph.x + shift_right, glyph.y + shift_down),
            })
            .collect(),
        label: None,
    })
}
