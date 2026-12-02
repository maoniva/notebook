use drawing::{Colour, DisplayItem, DisplayList, GlyphRun, Path, PathStep, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Size};
use host_contract::Frame;

use crate::drawn_items::font_tables::{FontTables, GlyphBox};

mod font_tables;

/// One thing a frame drew, as a host would see it on screen: in the app area's coordinates, inside every clip around
/// it, at the opacity of every fade around it and at the size of every scaling around it.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnItem {
    /// What kind of thing it is.
    pub shape: DrawnShape,
    /// Its colour, with the opacity of every fade around it multiplied into its alpha.
    pub colour: Colour,
    /// The rectangle it covers, cut to the clips around it: a fill's or a rounded rectangle's own rectangle, the
    /// rectangle that casts a shadow, a stroke's points widened by half its pen, and a glyph run's ink.
    pub bounds: Rect,
}

/// What kind of thing a frame drew, and what of it besides its colour and its bounds.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawnShape {
    /// A rectangle filled with one colour.
    Fill,
    /// A rectangle filled with one colour at its top that fades to clear at its bottom.
    FillFadingDown,
    /// A rectangle clear at its top that fades to one colour at its bottom.
    FillFadingUp,
    /// A rectangle with rounded corners, filled with one colour.
    RoundedRect {
        /// The radius of its corners.
        corner_radius: f32,
    },
    /// The shadow a rectangle with rounded corners casts.
    Shadow {
        /// The radius of the casting rectangle's corners.
        corner_radius: f32,
        /// How far below the rectangle the shadow falls.
        drop: f32,
        /// The standard deviation of its blur.
        blur_deviation: f32,
    },
    /// A path drawn with a pen.
    Stroke {
        /// How wide the pen is.
        width: f32,
    },
    /// Glyphs from one font.
    Text(DrawnText),
}

/// What a glyph run drew besides its colour and its ink.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnText {
    /// The font the glyphs come from.
    pub font: DrawnFont,
    /// The font size, in pixels per em.
    pub font_size: f32,
    /// How far down the app area the first glyph's baseline lies.
    pub baseline: f32,
}

/// A font as a person names it: its full name and where its variation axes are set.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnFont {
    /// The font's full name, as its `name` table gives it, such as `Inter Regular`.
    pub name: String,
    /// Each variation axis the glyph run sets, by its tag, at its value in the axis's own units to a tenth, such as
    /// `wght` at 700; none when the run leaves every axis at its default.
    pub axes: Vec<(String, f32)>,
}

/// Every item `frame` draws, in drawing order: its display list, then what it gives to go over the selection.
#[must_use]
pub fn drawn_items(frame: &Frame) -> Vec<DrawnItem> {
    let mut items = Vec::new();
    let whole_area = Rect::new(Point::new(0.0, 0.0), frame.size);
    for list in [&frame.display_list, &frame.over_selection] {
        read_list(list, Placing::app_area(whole_area), &mut items);
    }
    items
}

/// A glyph run as `frame` places it: its label, its origin in the app area and the characters its glyphs show.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedGlyphRun<'f> {
    /// What the run belongs to, as the code that drew it labelled it, such as a block's id; `None` for a run it did not
    /// label.
    pub label: Option<u128>,
    /// The point in the app area the glyphs' places are measured from, such as the top left corner of a block's text.
    pub origin: Point,
    /// The run as the display list holds it.
    pub run: &'f GlyphRun,
}

impl PlacedGlyphRun<'_> {
    /// The characters the run's glyphs show, as its font's `cmap` table maps them, in order, with U+FFFD for a glyph
    /// no character maps to.
    #[must_use]
    pub fn characters(&self) -> String {
        let tables = FontTables::of(&self.run.font);
        self.run
            .glyphs
            .iter()
            .map(|glyph| tables.character_of(glyph.id).unwrap_or('\u{fffd}'))
            .collect()
    }
}

/// Every glyph run `frame` draws, in drawing order, placed inside every scaling around it, whether or not a clip or a
/// fade leaves any of it showing.
#[must_use]
pub fn placed_glyph_runs(frame: &Frame) -> Vec<PlacedGlyphRun<'_>> {
    let mut runs = Vec::new();
    let whole_area = Rect::new(Point::new(0.0, 0.0), frame.size);
    for list in [&frame.display_list, &frame.over_selection] {
        place_runs(list, Placing::app_area(whole_area), &mut runs);
    }
    runs
}

fn place_runs<'f>(list: &'f DisplayList, placing: Placing, runs: &mut Vec<PlacedGlyphRun<'f>>) {
    for item in list.items() {
        match item {
            DisplayItem::Clip { items: inner, .. } | DisplayItem::Faded { items: inner, .. } => {
                place_runs(inner, placing, runs);
            }
            DisplayItem::Scaled {
                scaling,
                items: inner,
            } => place_runs(inner, placing.scaled(*scaling), runs),
            DisplayItem::GlyphRun(run) => runs.push(PlacedGlyphRun {
                label: run.label,
                origin: placing.point(run.origin),
                run,
            }),
            _ => {}
        }
    }
}

/// Every item `frame` lays out, in drawing order, where the display list puts it before any clip, fade or scaling
/// around it: as a control that fades and grows in and out is placed, whatever of it shows.
#[must_use]
pub fn laid_out_items(frame: &Frame) -> Vec<DrawnItem> {
    let mut items = Vec::new();
    let everywhere = Rect::new(
        Point::new(f32::MIN / 2.0, f32::MIN / 2.0),
        Size::new(f32::MAX, f32::MAX),
    );
    for list in [&frame.display_list, &frame.over_selection] {
        read_laid_out(list, Placing::app_area(everywhere), &mut items);
    }
    items
}

fn read_laid_out(list: &DisplayList, placing: Placing, items: &mut Vec<DrawnItem>) {
    for item in list.items() {
        match item {
            DisplayItem::Clip { items: inner, .. }
            | DisplayItem::Faded { items: inner, .. }
            | DisplayItem::Scaled { items: inner, .. } => read_laid_out(inner, placing, items),
            laid_out => items.extend(read_item(laid_out, &placing)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Placing {
    factor: f32,
    offset_after_factor: Point,
    clip: Rect,
    opacity: u8,
}

impl Placing {
    const fn app_area(area: Rect) -> Self {
        Self {
            factor: 1.0,
            offset_after_factor: Point::new(0.0, 0.0),
            clip: area,
            opacity: u8::MAX,
        }
    }

    const fn point(&self, point: Point) -> Point {
        Point::new(
            point.x.mul_add(self.factor, self.offset_after_factor.x),
            point.y.mul_add(self.factor, self.offset_after_factor.y),
        )
    }

    fn rect(&self, rect: Rect) -> Rect {
        Rect::new(
            self.point(rect.origin),
            Size::new(
                rect.size.width * self.factor,
                rect.size.height * self.factor,
            ),
        )
    }

    fn length(&self, length: f32) -> f32 {
        length * self.factor
    }

    fn scaled(self, scaling: Scaling) -> Self {
        let about = scaling.about;
        let moved = Point::new(
            about.x * (1.0 - scaling.factor),
            about.y * (1.0 - scaling.factor),
        );
        Self {
            factor: self.factor * scaling.factor,
            offset_after_factor: self.point(moved),
            ..self
        }
    }

    fn clipped(self, rect: Rect) -> Option<Self> {
        let clip = self.clip.overlap(self.rect(rect))?;
        Some(Self { clip, ..self })
    }

    fn faded(self, opacity: u8) -> Self {
        Self {
            opacity: faded_alpha(self.opacity, opacity),
            ..self
        }
    }

    fn drawn(&self, shape: DrawnShape, colour: Colour, bounds: Rect) -> Option<DrawnItem> {
        let alpha = faded_alpha(colour.alpha, self.opacity);
        if alpha == 0 {
            return None;
        }
        Some(DrawnItem {
            shape,
            colour: Colour { alpha, ..colour },
            bounds: self.clip.overlap(bounds)?,
        })
    }
}

fn faded_alpha(alpha: u8, opacity: u8) -> u8 {
    let faded = (u16::from(alpha) * u16::from(opacity) + 127) / 255;
    u8::try_from(faded).unwrap_or(u8::MAX)
}

fn read_list(list: &DisplayList, placing: Placing, items: &mut Vec<DrawnItem>) {
    for item in list.items() {
        match item {
            DisplayItem::Clip {
                rect, items: inner, ..
            } => {
                if let Some(clipped) = placing.clipped(*rect) {
                    read_list(inner, clipped, items);
                }
            }
            DisplayItem::Faded {
                opacity,
                items: inner,
            } => read_list(inner, placing.faded(*opacity), items),
            DisplayItem::Scaled {
                scaling,
                items: inner,
            } => read_list(inner, placing.scaled(*scaling), items),
            drawn => items.extend(read_item(drawn, &placing)),
        }
    }
}

fn read_item(item: &DisplayItem, placing: &Placing) -> Option<DrawnItem> {
    let (shape, colour, bounds) = match item {
        DisplayItem::FillRect { rect, colour } => (DrawnShape::Fill, *colour, placing.rect(*rect)),
        DisplayItem::FillRectFadingDown { rect, colour } => {
            (DrawnShape::FillFadingDown, *colour, placing.rect(*rect))
        }
        DisplayItem::FillRectFadingUp { rect, colour } => {
            (DrawnShape::FillFadingUp, *colour, placing.rect(*rect))
        }
        DisplayItem::FillRoundedRect {
            rect,
            corner_radius,
            colour,
        } => (
            DrawnShape::RoundedRect {
                corner_radius: placing.length(*corner_radius),
            },
            *colour,
            placing.rect(*rect),
        ),
        DisplayItem::RoundedRectShadow(shadow) => read_shadow(shadow, placing),
        DisplayItem::StrokePath {
            path,
            width,
            colour,
        } => (
            DrawnShape::Stroke {
                width: placing.length(*width),
            },
            *colour,
            placing.rect(stroke_bounds(path, *width)?),
        ),
        DisplayItem::GlyphRun(run) => read_glyph_run(run, placing)?,
        DisplayItem::Clip { .. } | DisplayItem::Faded { .. } | DisplayItem::Scaled { .. } => {
            return None;
        }
    };
    placing.drawn(shape, colour, bounds)
}

fn read_shadow(shadow: &RoundedRectShadow, placing: &Placing) -> (DrawnShape, Colour, Rect) {
    (
        DrawnShape::Shadow {
            corner_radius: placing.length(shadow.corner_radius),
            drop: placing.length(shadow.drop),
            blur_deviation: placing.length(shadow.blur_deviation),
        },
        shadow.colour,
        placing.rect(shadow.rect),
    )
}

fn stroke_bounds(path: &Path, width: f32) -> Option<Rect> {
    let points = path.steps().iter().flat_map(|step| match *step {
        PathStep::MoveTo(point) | PathStep::LineTo(point) => vec![point],
        PathStep::CubicTo(first, second, last) => vec![first, second, last],
    });
    let reach = width / 2.0;
    bounding_box(points.map(|point| {
        Rect::new(
            Point::new(point.x - reach, point.y - reach),
            Size::new(width, width),
        )
    }))
}

fn bounding_box(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects
        .map(|rect| {
            (
                rect.origin.x,
                rect.origin.y,
                rect.origin.x + rect.size.width,
                rect.origin.y + rect.size.height,
            )
        })
        .reduce(|(left, top, right, bottom), (l, t, r, b)| {
            (left.min(l), top.min(t), right.max(r), bottom.max(b))
        })
        .map(|(left, top, right, bottom)| {
            Rect::new(Point::new(left, top), Size::new(right - left, bottom - top))
        })
}

fn read_glyph_run(run: &GlyphRun, placing: &Placing) -> Option<(DrawnShape, Colour, Rect)> {
    let tables = FontTables::of(&run.font);
    let pixels_per_unit = run.font_size / tables.units_per_em();
    let ink = bounding_box(run.glyphs.iter().filter_map(|glyph| {
        let GlyphBox {
            left,
            top,
            right,
            bottom,
        } = tables.glyph_box(glyph.id)?;
        let baseline = Point::new(run.origin.x + glyph.place.x, run.origin.y + glyph.place.y);
        Some(Rect::new(
            Point::new(
                left.mul_add(pixels_per_unit, baseline.x),
                (-top).mul_add(pixels_per_unit, baseline.y),
            ),
            Size::new(
                (right - left) * pixels_per_unit,
                (top - bottom) * pixels_per_unit,
            ),
        ))
    }))?;
    let first_baseline = run.origin.y + run.glyphs.first().map_or(0.0, |glyph| glyph.place.y);
    let text = DrawnText {
        font: DrawnFont {
            name: tables.full_name(),
            axes: tables.axes_at(&run.normalized_coords),
        },
        font_size: placing.length(run.font_size),
        baseline: placing.point(Point::new(0.0, first_baseline)).y,
    };
    Some((DrawnShape::Text(text), run.colour, placing.rect(ink)))
}
