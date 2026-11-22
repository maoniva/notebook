use geometry::{Point, Rect, Scaling, Size};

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
    /// A rectangle filled with one colour at its top edge that fades evenly to clear at its bottom edge, as the
    /// paper fades the notes out under a phone's status bar.
    FillRectFadingDown {
        /// Where the rectangle is.
        rect: Rect,
        /// The colour at its top edge.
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
    /// The soft shadow a rectangle with its corners rounded to quarter circles casts, drawn only outside the
    /// rectangle.
    RoundedRectShadow(RoundedRectShadow),
    /// Glyphs from one font, at one size, in one colour.
    GlyphRun(GlyphRun),
    /// A path's line drawn with a pen of one width, with round ends and round corners, in one colour.
    StrokePath {
        /// The line the pen follows.
        path: Path,
        /// How wide the pen is.
        width: f32,
        /// The colour it draws in.
        colour: Colour,
    },
    /// Items drawn only inside a rectangle whose corners are rounded to quarter circles.
    Clip {
        /// Where the rectangle is, corners and all.
        rect: Rect,
        /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
        corner_radius: f32,
        /// What is drawn inside it, from back to front.
        items: DisplayList,
    },
    /// Items drawn together as one picture, which is then laid over what is behind it at part of its opacity, as a
    /// control part way through a fade is: where the items overlap, they cover one another as they do unfaded.
    Faded {
        /// How much of the picture shows: from 0 for none of it to 255 for all of it.
        opacity: u8,
        /// What is drawn, from back to front.
        items: DisplayList,
    },
    /// Items drawn smaller or larger about a point, as a bar of controls growing in or shrinking away is: every
    /// shape, glyph, clip and shadow among them, its blur included, is drawn as it would be at the scaled size.
    Scaled {
        /// The point the items are scaled about, and by how much.
        scaling: Scaling,
        /// What is drawn, from back to front.
        items: DisplayList,
    },
}

/// A line made of straight and curved pieces, each starting where the one before ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    steps: Vec<PathStep>,
}

impl Path {
    /// The path these steps make, in order.
    #[must_use]
    pub const fn new(steps: Vec<PathStep>) -> Self {
        Self { steps }
    }

    /// Its steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[PathStep] {
        &self.steps
    }
}

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathStep {
    /// Lifts the pen and puts it down at a point, starting a new piece of line.
    MoveTo(Point),
    /// A straight line to a point.
    LineTo(Point),
    /// A cubic Bézier curve to the last point, pulled towards the first two.
    CubicTo(Point, Point, Point),
}

/// The soft shadow a rectangle with its corners rounded to quarter circles casts, as a floating control's.
///
/// It is the rectangle moved down by `drop`, blurred with a Gaussian of `blur_deviation`, in one colour, and drawn
/// only outside the rectangle itself, so that a see-through fill drawn over the rectangle shows what is behind it
/// with no shadow mixed in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedRectShadow {
    /// Where the rectangle casting the shadow is, corners and all.
    pub rect: Rect,
    /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
    pub corner_radius: f32,
    /// How far below the rectangle its shadow falls.
    pub drop: f32,
    /// The standard deviation of the blur, how far the shadow's edge spreads as it fades: it is all but clear three
    /// times this far out.
    pub blur_deviation: f32,
    /// The colour where the shadow is deepest.
    pub colour: Colour,
}

impl RoundedRectShadow {
    /// How many standard deviations of its blur the shadow reaches beyond its rectangle moved down: past that it
    /// is drawn clear.
    pub const REACH_IN_DEVIATIONS: f32 = 3.0;

    /// The rectangle outside which the shadow is drawn clear, which holds its own rectangle too: the rectangle moved
    /// down by the drop and spread by [`Self::REACH_IN_DEVIATIONS`] of its blur on every side.
    #[must_use]
    pub fn reach(&self) -> Rect {
        let spread = self.blur_deviation * Self::REACH_IN_DEVIATIONS;
        let dropped = Rect::new(
            Point::new(self.rect.origin.x - spread, self.rect.origin.y + self.drop - spread),
            Size::new(
                spread.mul_add(2.0, self.rect.size.width),
                spread.mul_add(2.0, self.rect.size.height),
            ),
        );
        dropped.spanning(self.rect)
    }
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
