use geometry::{Point, Rect};

use crate::{Colour, FontData};

/// What to draw, in order from back to front, in pixels that do not depend on the screen's density.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    items: Vec<DisplayItem>,
}

impl DisplayList {
    /// A display list that draws nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Adds an item in front of everything already in the list.
    pub fn push(&mut self, item: DisplayItem) {
        self.items.push(item);
    }

    /// The items, from back to front.
    #[must_use]
    pub fn items(&self) -> &[DisplayItem] {
        &self.items
    }
}

/// One thing a display list draws.
#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    /// A rectangle filled with one colour.
    FillRect {
        /// Where the rectangle is.
        rect: Rect,
        /// The colour it is filled with.
        colour: Colour,
    },
    /// A rectangle with its corners rounded to quarter circles, filled with one colour.
    FillRoundedRect {
        /// Where the rectangle is, corners and all.
        rect: Rect,
        /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
        corner_radius: f32,
        /// The colour it is filled with.
        colour: Colour,
    },
    /// Glyphs from one font, at one size, in one colour.
    GlyphRun(GlyphRun),
}

/// Glyphs from one font, at one size, in one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    /// The font the glyphs come from.
    pub font: FontData,
    /// The font size, in pixels per em.
    pub font_size: f32,
    /// Where the font's variation axes are set, such as its weight, normalized as OpenType defines it in units of
    /// 1/16384. Empty means every axis at its default.
    pub normalized_coords: Vec<i16>,
    /// The colour the glyphs are filled with.
    pub colour: Colour,
    /// The point the glyphs' places are measured from.
    pub origin: Point,
    /// The glyphs.
    pub glyphs: Vec<Glyph>,
}

/// One glyph of a glyph run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// The glyph's number in its font. It is not a character.
    pub id: u32,
    /// Where the glyph's origin sits on its baseline, measured from the run's origin.
    pub place: Point,
}
