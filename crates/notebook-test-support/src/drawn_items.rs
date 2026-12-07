use drawing::{
    Colour, DisplayItem, DisplayList, GlyphRun, Group, Path, PathStep, RoundedRectShadow,
};
use geometry::{Point, Rect, Size, Vector};
use host_contract::Frame;

use crate::drawn_items::font_tables::{FontTables, GlyphBox};

mod font_tables;
mod rows_drawn;

pub use rows_drawn::{DrawnRow, first_row_drawn};

/// One thing a frame drew, as a host would see it on screen: in the app area's coordinates, inside every clip around
/// it, and moved, scaled, turned and faded by every group around it.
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

/// Whether two frames show the same, as a host presents them.
///
/// They show the same with the same size, scale and platform paste control, and the same items drawn under the
/// selection and over it, whatever key or content number their layer groups carry.
#[must_use]
pub fn frames_show_the_same(first: &Frame, second: &Frame) -> bool {
    let under_selection = |frame: &Frame| Frame {
        over_selection: DisplayList::new(),
        ..frame.clone()
    };
    let over_selection = |frame: &Frame| Frame {
        display_list: frame.over_selection.clone(),
        over_selection: DisplayList::new(),
        ..frame.clone()
    };
    first.size == second.size
        && first.scale == second.scale
        && first.paste_control == second.paste_control
        && drawn_items(&under_selection(first)) == drawn_items(&under_selection(second))
        && drawn_items(&over_selection(first)) == drawn_items(&over_selection(second))
}

/// The rectangle each layer group of `frame`'s display list covers, placed in the app area, in drawing order.
#[must_use]
pub fn layer_groups_covering(frame: &Frame) -> Vec<Rect> {
    let mut covering = Vec::new();
    let whole_area = Rect::new(Point::new(0.0, 0.0), frame.size);
    gather_layer_groups(
        &frame.display_list,
        Placing::app_area(whole_area),
        &mut covering,
    );
    covering
}

fn gather_layer_groups(list: &DisplayList, placing: Placing, covering: &mut Vec<Rect>) {
    for item in list.items() {
        match item {
            DisplayItem::Clip { items: inner, .. } => {
                gather_layer_groups(inner, placing, covering);
            }
            DisplayItem::Group(group) => {
                let in_group = placing.grouped(group);
                if let Some(layer) = group.layer {
                    covering.push(in_group.rect(layer.covered));
                }
                gather_layer_groups(&group.items, in_group, covering);
            }
            _ => {}
        }
    }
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

/// Every glyph run `frame` draws, in drawing order, placed inside every group around it, whether or not a clip or a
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
            DisplayItem::Clip { items: inner, .. } => place_runs(inner, placing, runs),
            DisplayItem::Group(group) => place_runs(&group.items, placing.grouped(group), runs),
            DisplayItem::GlyphRun(run) => runs.push(PlacedGlyphRun {
                label: run.label,
                origin: placing.point(run.origin),
                run,
            }),
            _ => {}
        }
    }
}

/// Every item `frame` lays out, in drawing order, where the display list puts it with every group's offset but before
/// any clip around it and any group's scaling, turn or fade: as a control that fades and grows in and out is placed,
/// whatever of it shows.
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
            DisplayItem::Clip { items: inner, .. } => read_laid_out(inner, placing, items),
            DisplayItem::Group(group) => {
                read_laid_out(&group.items, placing.moved(group.offset), items);
            }
            laid_out => items.extend(read_item(laid_out, &placing)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Placing {
    factor: f32,
    turned: bool,
    turn_cos: f32,
    turn_sin: f32,
    offset_after_turn_and_factor: Point,
    clip: Rect,
    opacity: u8,
}

impl Placing {
    const fn app_area(area: Rect) -> Self {
        Self {
            factor: 1.0,
            turned: false,
            turn_cos: 1.0,
            turn_sin: 0.0,
            offset_after_turn_and_factor: Point::new(0.0, 0.0),
            clip: area,
            opacity: u8::MAX,
        }
    }

    fn turned_scaled(&self, point: Point) -> Point {
        let turned = turned_about_origin(point, self.turn_cos, self.turn_sin);
        Point::new(turned.x * self.factor, turned.y * self.factor)
    }

    fn point(&self, point: Point) -> Point {
        if !self.turned {
            return Point::new(
                point
                    .x
                    .mul_add(self.factor, self.offset_after_turn_and_factor.x),
                point
                    .y
                    .mul_add(self.factor, self.offset_after_turn_and_factor.y),
            );
        }
        let turned = self.turned_scaled(point);
        Point::new(
            turned.x + self.offset_after_turn_and_factor.x,
            turned.y + self.offset_after_turn_and_factor.y,
        )
    }

    fn rect(&self, rect: Rect) -> Rect {
        if !self.turned {
            return Rect::new(
                self.point(rect.origin),
                Size::new(
                    rect.size.width * self.factor,
                    rect.size.height * self.factor,
                ),
            );
        }
        let Rect { origin, size } = rect;
        let corners = [
            origin,
            Point::new(origin.x + size.width, origin.y),
            Point::new(origin.x, origin.y + size.height),
            Point::new(origin.x + size.width, origin.y + size.height),
        ];
        let placed = corners.map(|corner| self.point(corner));
        let left = placed.iter().map(|point| point.x).fold(f32::MAX, f32::min);
        let right = placed.iter().map(|point| point.x).fold(f32::MIN, f32::max);
        let top = placed.iter().map(|point| point.y).fold(f32::MAX, f32::min);
        let bottom = placed.iter().map(|point| point.y).fold(f32::MIN, f32::max);
        Rect::new(Point::new(left, top), Size::new(right - left, bottom - top))
    }

    fn length(&self, length: f32) -> f32 {
        length * self.factor
    }

    fn moved(self, offset: Vector) -> Self {
        Self {
            offset_after_turn_and_factor: self.point(Point::new(offset.x, offset.y)),
            ..self
        }
    }

    fn grouped(self, group: &Group) -> Self {
        let Group { scaling, turn, .. } = group;
        let (turn_sin, turn_cos) = if turn.is_none() {
            (0.0, 1.0)
        } else {
            turn.degrees.to_radians().sin_cos()
        };
        let turned_about = turned_about_origin(turn.about, turn_cos, turn_sin);
        let about = scaling.about;
        let in_group = Point::new(
            scaling.factor.mul_add(
                turn.about.x - turned_about.x,
                about.x.mul_add(1.0 - scaling.factor, group.offset.x),
            ),
            scaling.factor.mul_add(
                turn.about.y - turned_about.y,
                about.y.mul_add(1.0 - scaling.factor, group.offset.y),
            ),
        );
        Self {
            factor: self.factor * scaling.factor,
            turned: self.turned || !turn.is_none(),
            turn_cos: self.turn_cos.mul_add(turn_cos, -(self.turn_sin * turn_sin)),
            turn_sin: self.turn_sin.mul_add(turn_cos, self.turn_cos * turn_sin),
            offset_after_turn_and_factor: self.point(in_group),
            opacity: faded_alpha(self.opacity, group.opacity),
            ..self
        }
    }

    fn clipped(self, rect: Rect) -> Option<Self> {
        let clip = self.clip.overlap(self.rect(rect))?;
        Some(Self { clip, ..self })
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

fn turned_about_origin(point: Point, turn_cos: f32, turn_sin: f32) -> Point {
    Point::new(
        point.x.mul_add(turn_cos, -(point.y * turn_sin)),
        point.x.mul_add(turn_sin, point.y * turn_cos),
    )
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
            DisplayItem::Group(group) => read_list(&group.items, placing.grouped(group), items),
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
        DisplayItem::Clip { .. } | DisplayItem::Group(_) => {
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

/// How far apart two lengths read from frames, or one written to hundredths in a script and one read, may lie and
/// still be the same: half a hundredth, with room for the rounding of an `f32`.
pub const SAME_PLACE_SLACK: f32 = 0.006;

fn bounding_box(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|covered, rect| covered.union(rect))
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
    let first_place = run
        .glyphs
        .first()
        .map_or(Point::new(0.0, 0.0), |glyph| glyph.place);
    let first_baseline = Point::new(run.origin.x + first_place.x, run.origin.y + first_place.y);
    let text = DrawnText {
        font: DrawnFont {
            name: tables.full_name(),
            axes: tables.axes_at(&run.normalized_coords),
        },
        font_size: placing.length(run.font_size),
        baseline: placing.point(first_baseline).y,
    };
    Some((DrawnShape::Text(text), run.colour, placing.rect(ink)))
}
