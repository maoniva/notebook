use drawing::{Colour, DisplayItem, DisplayList, GlyphRun, Path, PathStep, RoundedRectShadow};
use drawing_skia::SurfaceSplitter;
use geometry::{Point, Rect, Size};
use host_contract::{Frame, SheetArea};

use crate::drawn_items::font_tables::{FontTables, GlyphBox};
use crate::drawn_items::placing::Placing;

mod font_tables;
mod placing;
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
    /// rectangle that casts a shadow, a stroke's points widened by half its pen, a filled path's points, and a glyph
    /// run's ink.
    pub bounds: Rect,
}

/// What kind of thing a frame drew, and what of it besides its colour and its bounds.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawnShape {
    /// A rectangle filled with one colour.
    Fill,
    /// A rectangle filled with one colour at its top that fades to clear at its bottom.
    FillFadingDown,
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
    /// All a path encloses, filled with one colour.
    FilledPath,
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

/// Every item `frame` draws, in drawing order.
#[must_use]
pub fn drawn_items(frame: &Frame) -> Vec<DrawnItem> {
    list_drawn_items(&frame.display_list, frame.size)
}

/// Every item `frame` draws in the platform sheet, in drawing order and in app area coordinates, or `None` when it draws
/// no sheet.
pub fn drawn_items_in_sheet(frame: &Frame) -> Option<Vec<DrawnItem>> {
    let sheet = frame.sheet.as_ref()?;
    let mut items = list_drawn_items(&sheet.display_list, sheet.size);
    for item in &mut items {
        item.bounds.origin = SheetArea::in_app_area_coordinates(item.bounds.origin);
        if let DrawnShape::Text(text) = &mut item.shape {
            text.baseline = SheetArea::in_app_area_coordinates(Point::new(0.0, text.baseline)).y;
        }
    }
    Some(items)
}

fn list_drawn_items(list: &DisplayList, size: Size) -> Vec<DrawnItem> {
    let mut items = Vec::new();
    let whole_area = Rect::new(Point::new(0.0, 0.0), size);
    read_list(list, Placing::app_area(whole_area), &mut items);
    items
}

/// Whether two frames show the same, as a host presents them on its surfaces.
///
/// They show the same with the same size and scale, the same platform's views, and the same items drawn on each
/// surface around them, whatever key or content number their layer groups carry.
#[must_use]
pub fn frames_show_the_same(first: &Frame, second: &Frame) -> bool {
    let mut splitter = SurfaceSplitter::default();
    let mut split = |frame: &Frame| splitter.split(&frame.display_list, frame.size, frame.scale);
    let (first_split, second_split) = (split(first), split(second));
    let same_items = |first_list: &DisplayList, second_list: &DisplayList| {
        list_drawn_items(first_list, first.size) == list_drawn_items(second_list, second.size)
    };
    first.size == second.size
        && first.scale == second.scale
        && first_split.views == second_split.views
        && same_items(&first_split.main, &second_split.main)
        && first_split.upper.len() == second_split.upper.len()
        && (first_split.upper.iter().zip(&second_split.upper)).all(|(one, other)| {
            one.views_under == other.views_under
                && one.rect == other.rect
                && same_items(&one.display_list, &other.display_list)
        })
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
    place_runs(
        &frame.display_list,
        Placing::app_area(whole_area),
        &mut runs,
    );
    runs
}

/// The characters `frame` drew from `place` rightwards on the line of text just above or around it, in drawing order:
/// those of one label, such as one block's, and where blocks lie over each other, those of the one drawn last there.
#[must_use]
pub fn glyphs_drawn_from(frame: &Frame, place: Point) -> String {
    let runs: Vec<(Option<u128>, String)> = placed_glyph_runs(frame)
        .iter()
        .map(|run| (run.label, characters_of_run_from(run, place)))
        .filter(|(_, characters)| !characters.is_empty())
        .collect();
    let drawn_last = runs.last().and_then(|(label, _)| *label);
    runs.into_iter()
        .filter(|(label, _)| *label == drawn_last)
        .map(|(_, characters)| characters)
        .collect()
}

fn characters_of_run_from(run: &PlacedGlyphRun<'_>, place: Point) -> String {
    let characters = run.characters();
    run.run
        .glyphs
        .iter()
        .zip(characters.chars())
        .filter(|(glyph, _)| {
            let baseline = run.origin.y + glyph.place.y;
            (0.0..run.run.font_size).contains(&(place.y - baseline))
                && run.origin.x + glyph.place.x > place.x - 1.0
        })
        .map(|(_, character)| character)
        .collect()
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
    read_laid_out(
        &frame.display_list,
        Placing::app_area(everywhere),
        &mut items,
    );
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
        DisplayItem::StrokeRoundedRect {
            rect,
            width,
            colour,
            ..
        } => (
            DrawnShape::Stroke {
                width: placing.length(*width),
            },
            *colour,
            placing.rect(Rect::new(
                Point::new(rect.origin.x - width / 2.0, rect.origin.y - width / 2.0),
                Size::new(rect.size.width + width, rect.size.height + width),
            )),
        ),
        DisplayItem::StrokePath {
            path,
            width,
            colour,
        } => (
            DrawnShape::Stroke {
                width: placing.length(*width),
            },
            *colour,
            placing.rect(path_bounds(path, *width)?),
        ),
        DisplayItem::FillPath { path, colour } => (
            DrawnShape::FilledPath,
            *colour,
            placing.rect(path_bounds(path, 0.0)?),
        ),
        DisplayItem::GlyphRun(run) => read_glyph_run(run, placing)?,
        DisplayItem::Clip { .. } | DisplayItem::Group(_) | DisplayItem::PlatformViewSlot(_) => {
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

fn path_bounds(path: &Path, pen_width: f32) -> Option<Rect> {
    let points = path.steps().iter().flat_map(|step| match *step {
        PathStep::MoveTo(point) | PathStep::LineTo(point) => vec![point],
        PathStep::CubicTo(first, second, last) => vec![first, second, last],
    });
    let reach = pen_width / 2.0;
    bounding_box(points.map(|point| {
        Rect::new(
            Point::new(point.x - reach, point.y - reach),
            Size::new(pen_width, pen_width),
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
