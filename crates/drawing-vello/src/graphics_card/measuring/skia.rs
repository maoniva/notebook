//! A display list drawn with Skia's canvas calls, item for item as the crate draws it with vello's, for the
//! measuring build's Skia test mode alone. Glyphs are drawn by their ids at their places, from the font's own bytes.
//! It is throwaway code: its pixels are close to vello's, not equal.

use drawing::RoundedRectShadow;
use drawing::{Colour, DisplayItem, DisplayList, FontData, FrameSize, GlyphRun, PathStep};
use geometry::{Scale, Scaling};
use skia_safe::font_arguments::{VariationPosition, variation_position::Coordinate};
use skia_safe::{
    AlphaType, BlurStyle, Canvas, ClipOp, Color, ColorType, Data, Font, FontArguments, FontHinting,
    FontMgr, FourByteTag, ImageInfo, MaskFilter, Paint, PaintStyle, PathBuilder, Point, RRect,
    Rect, TileMode, Typeface, font::Edging, paint, surfaces,
};

const FVAR_AXIS_COUNT_AT: usize = 8;
const FVAR_AXIS_SIZE_AT: usize = 10;
const FVAR_AXES_AT: usize = 4;
const NORMALIZED_ONE: f32 = 16384.0;
const FIXED_ONE: f32 = 65536.0;

/// How much of a display list Skia drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkiaDrawn {
    /// Glyphs drawn.
    pub glyphs: usize,
    /// Glyphs left out because Skia could not read their font.
    pub glyphs_skipped: usize,
    /// Rectangles, rounded rectangles, fades, shadows and paths drawn.
    pub shapes: usize,
}

/// The typefaces Skia made from the fonts of the display lists drawn so far.
pub struct SkiaFonts {
    manager: FontMgr,
    files: Vec<(FontData, Option<Typeface>)>,
    varied: Vec<(FontData, Vec<i16>, Option<Typeface>)>,
}

impl std::fmt::Debug for SkiaFonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkiaFonts")
            .field("files", &self.files.len())
            .field("varied", &self.varied.len())
            .finish_non_exhaustive()
    }
}

impl Default for SkiaFonts {
    fn default() -> Self {
        Self {
            manager: FontMgr::custom_empty().unwrap_or_else(FontMgr::new),
            files: Vec::new(),
            varied: Vec::new(),
        }
    }
}

impl SkiaFonts {
    fn file(&mut self, font: &FontData) -> Option<Typeface> {
        if let Some((_, typeface)) = self.files.iter().find(|(known, _)| known == font) {
            return typeface.clone();
        }
        let typeface = self
            .manager
            .new_from_data(Data::new_copy(font.bytes()), font.index());
        self.files.push((font.clone(), typeface.clone()));
        typeface
    }

    fn typeface(&mut self, run: &GlyphRun) -> Option<Typeface> {
        if let Some((_, _, typeface)) = self
            .varied
            .iter()
            .find(|(font, coords, _)| *font == run.font && *coords == run.normalized_coords)
        {
            return typeface.clone();
        }
        let file = self.file(&run.font);
        let design = design_coordinates(&run.font, &run.normalized_coords);
        let typeface = match (&file, design.is_empty()) {
            (Some(file), false) => {
                let arguments =
                    FontArguments::new().set_variation_design_position(VariationPosition {
                        coordinates: &design,
                    });
                file.clone_with_arguments(&arguments)
                    .or_else(|| Some(file.clone()))
            }
            _ => file,
        };
        self.varied.push((
            run.font.clone(),
            run.normalized_coords.clone(),
            typeface.clone(),
        ));
        typeface
    }
}

fn u16_at(table: &[u8], at: usize) -> Option<usize> {
    let bytes = table.get(at..at + 2)?;
    Some(usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
}

fn u32_at(table: &[u8], at: usize) -> Option<u32> {
    let bytes = table.get(at..at + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn fixed_at(table: &[u8], at: usize) -> Option<f32> {
    #[expect(
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        reason = "a 16.16 number of a font's axis, read as the signed value it is"
    )]
    let value = u32_at(table, at)? as i32 as f32;
    Some(value / FIXED_ONE)
}

/// Normalized coordinates as the font's own axis values, from its `fvar` table, leaving `avar` out.
fn design_coordinates(font: &FontData, normalized: &[i16]) -> Vec<Coordinate> {
    let read = |fvar: &[u8]| -> Option<Vec<Coordinate>> {
        let axes = u16_at(fvar, FVAR_AXES_AT)?;
        let count = u16_at(fvar, FVAR_AXIS_COUNT_AT)?;
        let size = u16_at(fvar, FVAR_AXIS_SIZE_AT)?;
        (0..count)
            .map(|axis| {
                let at = axes + axis * size;
                let tag = u32_at(fvar, at)?;
                let (least, default, most) = (
                    fixed_at(fvar, at + 4)?,
                    fixed_at(fvar, at + 8)?,
                    fixed_at(fvar, at + 12)?,
                );
                let by = f32::from(normalized.get(axis).copied().unwrap_or(0)) / NORMALIZED_ONE;
                let value = if by >= 0.0 {
                    by.mul_add(most - default, default)
                } else {
                    by.mul_add(default - least, default)
                };
                Some(Coordinate {
                    axis: FourByteTag::from(tag),
                    value,
                })
            })
            .collect()
    };
    if normalized.is_empty() {
        return Vec::new();
    }
    font.table(*b"fvar").and_then(read).unwrap_or_default()
}

/// Draws `list` at `scale` onto `canvas`, and says how much was drawn.
pub fn draw_display_list(
    canvas: &Canvas,
    fonts: &mut SkiaFonts,
    list: &DisplayList,
    scale: Scale,
) -> SkiaDrawn {
    let mut drawn = SkiaDrawn::default();
    canvas.save();
    canvas.scale((scale.0, scale.0));
    draw_items(canvas, fonts, list, &mut drawn);
    canvas.restore();
    drawn
}

/// Draws `list` at `scale` on the processor, onto white, and gives the pixels as premultiplied RGBA with how much
/// was drawn, or `None` when Skia made no surface of `size`.
#[must_use]
pub fn draw_on_processor(
    list: &DisplayList,
    scale: Scale,
    size: FrameSize,
) -> Option<(Vec<u8>, SkiaDrawn)> {
    let info = ImageInfo::new(
        (i32::from(size.width), i32::from(size.height)),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let mut surface = surfaces::raster(&info, None, None)?;
    surface.canvas().clear(Color::WHITE);
    let drawn = draw_display_list(surface.canvas(), &mut SkiaFonts::default(), list, scale);
    let row_bytes = usize::from(size.width) * 4;
    let mut pixels = vec![0_u8; row_bytes * usize::from(size.height)];
    surface
        .read_pixels(&info, &mut pixels, row_bytes, (0, 0))
        .then_some((pixels, drawn))
}

const fn colour(colour: Colour) -> Color {
    Color::from_argb(colour.alpha, colour.red, colour.green, colour.blue)
}

fn fill(of: Colour) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(colour(of));
    paint
}

fn rect(rect: geometry::Rect) -> Rect {
    Rect::from_xywh(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn rounded(of: geometry::Rect, radius: f32) -> RRect {
    RRect::new_rect_xy(rect(of), radius, radius)
}

fn draw_items(canvas: &Canvas, fonts: &mut SkiaFonts, list: &DisplayList, drawn: &mut SkiaDrawn) {
    for item in list.items() {
        match item {
            DisplayItem::FillRect { rect: r, colour: c } => {
                canvas.draw_rect(rect(*r), &fill(*c));
                drawn.shapes += 1;
            }
            DisplayItem::FillRectFadingDown { rect: r, colour: c } => {
                draw_fade(canvas, *r, *c, true);
                drawn.shapes += 1;
            }
            DisplayItem::FillRectFadingUp { rect: r, colour: c } => {
                draw_fade(canvas, *r, *c, false);
                drawn.shapes += 1;
            }
            DisplayItem::FillRoundedRect {
                rect: r,
                corner_radius,
                colour: c,
            } => {
                canvas.draw_rrect(rounded(*r, *corner_radius), &fill(*c));
                drawn.shapes += 1;
            }
            DisplayItem::RoundedRectShadow(shadow) => {
                draw_shadow(canvas, shadow);
                drawn.shapes += 1;
            }
            DisplayItem::GlyphRun(run) => draw_glyph_run(canvas, fonts, run, drawn),
            DisplayItem::StrokePath {
                path,
                width,
                colour: c,
            } => {
                draw_stroke(canvas, path.steps(), *width, *c);
                drawn.shapes += 1;
            }
            DisplayItem::Clip {
                rect: r,
                corner_radius,
                items,
            } => {
                canvas.save();
                canvas.clip_rrect(rounded(*r, *corner_radius), ClipOp::Intersect, true);
                draw_items(canvas, fonts, items, drawn);
                canvas.restore();
            }
            DisplayItem::Faded { opacity, items } => {
                canvas.save_layer_alpha(None, u32::from(*opacity));
                draw_items(canvas, fonts, items, drawn);
                canvas.restore();
            }
            DisplayItem::Scaled { scaling, items } => {
                canvas.save();
                scale_about(canvas, *scaling);
                draw_items(canvas, fonts, items, drawn);
                canvas.restore();
            }
        }
    }
}

fn scale_about(canvas: &Canvas, scaling: Scaling) {
    canvas.translate((scaling.about.x, scaling.about.y));
    canvas.scale((scaling.factor, scaling.factor));
    canvas.translate((-scaling.about.x, -scaling.about.y));
}

fn draw_stroke(canvas: &Canvas, steps: &[PathStep], width: f32, of: Colour) {
    let mut builder = PathBuilder::new();
    for step in steps {
        match *step {
            PathStep::MoveTo(to) => builder.move_to((to.x, to.y)),
            PathStep::LineTo(to) => builder.line_to((to.x, to.y)),
            PathStep::CubicTo(one, other, to) => {
                builder.cubic_to((one.x, one.y), (other.x, other.y), (to.x, to.y))
            }
        };
    }
    let mut pen = fill(of);
    pen.set_style(PaintStyle::Stroke);
    pen.set_stroke_width(width);
    pen.set_stroke_cap(paint::Cap::Round);
    pen.set_stroke_join(paint::Join::Round);
    canvas.draw_path(&builder.detach(), &pen);
}

fn draw_fade(canvas: &Canvas, r: geometry::Rect, of: Colour, down: bool) {
    let clear = Colour { alpha: 0, ..of };
    let colours = if down {
        [colour(of), colour(clear)]
    } else {
        [colour(clear), colour(of)]
    };
    let top = Point::new(r.origin.x, r.origin.y);
    let bottom = Point::new(r.origin.x, r.origin.y + r.size.height);
    let mut paint = Paint::default();
    #[expect(
        deprecated,
        reason = "the gradient call of skia-safe 0.157 that takes plain colours"
    )]
    let shader = skia_safe::gradient_shader::linear(
        (top, bottom),
        colours.as_slice(),
        None,
        TileMode::Clamp,
        None,
        None,
    );
    paint.set_shader(shader);
    canvas.draw_rect(rect(r), &paint);
}

fn draw_shadow(canvas: &Canvas, shadow: &RoundedRectShadow) {
    let mut dropped = shadow.rect;
    dropped.origin.y += shadow.drop;
    let mut paint = fill(shadow.colour);
    paint.set_mask_filter(MaskFilter::blur(
        BlurStyle::Normal,
        shadow.blur_deviation,
        true,
    ));
    canvas.save();
    canvas.clip_rrect(
        rounded(shadow.rect, shadow.corner_radius),
        ClipOp::Difference,
        true,
    );
    canvas.draw_rrect(rounded(dropped, shadow.corner_radius), &paint);
    canvas.restore();
}

fn draw_glyph_run(canvas: &Canvas, fonts: &mut SkiaFonts, run: &GlyphRun, drawn: &mut SkiaDrawn) {
    let Some(typeface) = fonts.typeface(run) else {
        drawn.glyphs_skipped += run.glyphs.len();
        return;
    };
    let mut font = Font::from_typeface(typeface, run.font_size);
    font.set_subpixel(true);
    font.set_edging(Edging::AntiAlias);
    font.set_hinting(FontHinting::None);
    let glyphs: Vec<u16> = run
        .glyphs
        .iter()
        .map(|glyph| u16::try_from(glyph.id).unwrap_or(0))
        .collect();
    let places: Vec<Point> = run
        .glyphs
        .iter()
        .map(|glyph| Point::new(glyph.place.x, glyph.place.y))
        .collect();
    drawn.glyphs += glyphs.len();
    canvas.draw_glyphs_at(
        &glyphs,
        places.as_slice(),
        (run.origin.x, run.origin.y),
        &font,
        &fill(run.colour),
    );
}
