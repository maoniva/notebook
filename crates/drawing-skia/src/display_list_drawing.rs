use drawing::{
    Colour, DisplayItem, DisplayList, GlyphRun, Group, Path, PathStep, RoundedRectShadow,
};
use geometry::{Point, Rect, Scale};
use skia_safe::font::Edging;
use skia_safe::gradient::{Colors, Gradient, Interpolation, shaders};
use skia_safe::paint::{Cap, Join, Style};
use skia_safe::{
    BlurStyle, Canvas, ClipOp, Color, Color4f, Font, FontHinting, MaskFilter, Paint, PathBuilder,
    RRect, TileMode,
};

use crate::ink_bounds::ink_bounds_of;
use crate::shadow_images::ShadowImages;
use crate::typefaces::Typefaces;

const PIXELS_LEFT_BETWEEN_CORNERS: f32 = 0.001;

/// Makes the canvas calls of `display_list` on `canvas`, at `scale`: the one translation of a display list into Skia's calls, which every target of the renderer shares.
///
/// A clip with square corners lets through whole device pixels, those whose centres it holds, and covers none part
/// way: its edges are moved to the nearest edges between device pixels before Ganesh sees it. So Ganesh cuts with the
/// graphics card's scissor wherever its edges fall, a clip narrower than half a device pixel among them, and compiles
/// no program for them, which a sidebar sliding shut would otherwise ask for at a new place on most frames, and Metal
/// compiled on the main thread on the Mac (#497).
pub fn draw_display_list(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    display_list: &DisplayList,
    scale: Scale,
) {
    canvas.save();
    canvas.scale((scale.0, scale.0));
    draw_items(canvas, kept_for_drawing, display_list);
    canvas.restore();
}

fn draw_items(canvas: &Canvas, kept_for_drawing: &mut KeptForDrawing, display_list: &DisplayList) {
    for item in display_list.items() {
        match item {
            DisplayItem::FillRect { rect, colour } => {
                canvas.draw_rect(skia_rect(*rect), &fill_paint(*colour));
            }
            DisplayItem::FillRectFadingDown { rect, colour } => {
                fill_rect_fading(canvas, *rect, [*colour, clear(*colour)]);
            }
            DisplayItem::FillRectFadingUp { rect, colour } => {
                fill_rect_fading(canvas, *rect, [clear(*colour), *colour]);
            }
            DisplayItem::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => {
                canvas.draw_rrect(rounded_rect(*rect, *corner_radius), &fill_paint(*colour));
            }
            DisplayItem::StrokeRoundedRect {
                rect,
                corner_radius,
                width,
                colour,
            } => {
                canvas.draw_rrect(
                    rounded_rect(*rect, *corner_radius),
                    &stroke_paint(*width, *colour),
                );
            }
            DisplayItem::StrokePath {
                path,
                width,
                colour,
            } => {
                canvas.draw_path(&skia_path(path), &stroke_paint(*width, *colour));
            }
            DisplayItem::FillPath { path, colour } => {
                canvas.draw_path(&skia_path(path), &fill_paint(*colour));
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                canvas.save();
                clip_to(canvas, *rect, *corner_radius);
                draw_items(canvas, kept_for_drawing, items);
                canvas.restore();
            }
            DisplayItem::Group(group) => draw_group(canvas, kept_for_drawing, group),
            DisplayItem::RoundedRectShadow(shadow) => {
                if !kept_for_drawing.shadow_images.draw(canvas, shadow) {
                    fill_shadow(canvas, shadow);
                }
            }
            DisplayItem::GlyphRun(glyph_run) => {
                fill_glyph_run(canvas, &mut kept_for_drawing.typefaces, glyph_run);
            }
            DisplayItem::PlatformViewSlot(_) => {}
        }
    }
}

/// What drawing keeps between frames: the typefaces made for glyph runs, and the images of shadows.
#[derive(Debug, Default)]
pub struct KeptForDrawing {
    /// The typefaces made for the glyph runs drawn so far.
    pub typefaces: Typefaces,
    /// The images of the shadows drawn so far.
    pub shadow_images: ShadowImages,
}

impl KeptForDrawing {
    /// Keeps typefaces made by the platform's own font machinery, and no shadow image yet.
    #[cfg(feature = "metal-device")]
    pub fn of_the_platform() -> Self {
        Self {
            typefaces: Typefaces::of_the_platform(),
            shadow_images: ShadowImages::default(),
        }
    }
}

fn draw_group(canvas: &Canvas, kept_for_drawing: &mut KeptForDrawing, group: &Group) {
    canvas.save();
    enter_coordinates_of(canvas, group);
    if group.opacity == u8::MAX {
        draw_items(canvas, kept_for_drawing, &group.items);
    } else {
        draw_faded_by_a_texture_of_its_ink(canvas, kept_for_drawing, group);
    }
    canvas.restore();
}

fn draw_faded_by_a_texture_of_its_ink(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    group: &Group,
) {
    if group.opacity == 0 {
        return;
    }
    let to_device = canvas.local_to_device();
    let bounds = ink_bounds_of(&mut kept_for_drawing.typefaces, |gathering| {
        gathering.canvas().set_matrix(&to_device);
        gathering.add_items(&group.items);
    });
    let Some(bounds) = bounds else {
        return;
    };
    canvas.save();
    canvas.reset_matrix();
    canvas.save_layer_alpha(skia_safe::Rect::from(bounds), group.opacity.into());
    canvas.set_matrix(&to_device);
    draw_items(canvas, kept_for_drawing, &group.items);
    canvas.restore();
    canvas.restore();
}

/// Moves, scales and turns `canvas` so that what is drawn on it next lies in the group's own coordinates.
pub fn enter_coordinates_of(canvas: &Canvas, group: &Group) {
    canvas.translate((group.offset.x, group.offset.y));
    let Group { scaling, turn, .. } = group;
    if !scaling.is_none() {
        canvas.translate((scaling.about.x, scaling.about.y));
        canvas.scale((scaling.factor, scaling.factor));
        canvas.translate((-scaling.about.x, -scaling.about.y));
    }
    if !turn.is_none() {
        canvas.rotate(
            turn.degrees,
            Some(skia_safe::Point::new(turn.about.x, turn.about.y)),
        );
    }
}

fn fill_rect_fading(canvas: &Canvas, rect: Rect, [top, bottom]: [Colour; 2]) {
    let colours = [colour4f(top), colour4f(bottom)];
    let gradient = Gradient::new(
        Colors::new_evenly_spaced(&colours, TileMode::Clamp, None),
        Interpolation::default(),
    );
    let x = rect.origin.x;
    let shader = shaders::linear_gradient(
        ((x, rect.origin.y), (x, rect.origin.y + rect.size.height)),
        &gradient,
        None,
    );
    let mut paint = Paint::default();
    paint.set_shader(shader);
    paint.set_anti_alias(true);
    canvas.draw_rect(skia_rect(rect), &paint);
}

fn fill_glyph_run(canvas: &Canvas, typefaces: &mut Typefaces, glyph_run: &GlyphRun) {
    let Some(font) = font_of(typefaces, glyph_run) else {
        return;
    };
    let (glyph_ids, places) = glyphs_and_places(glyph_run);
    let origin = (glyph_run.origin.x, glyph_run.origin.y);
    canvas.draw_glyphs_at(
        &glyph_ids,
        places.as_slice(),
        origin,
        &font,
        &fill_paint(glyph_run.colour),
    );
}

/// The font `glyph_run` is drawn with, or `None` when Skia cannot read it.
pub fn font_of(typefaces: &mut Typefaces, glyph_run: &GlyphRun) -> Option<Font> {
    let typeface = typefaces.typeface(&glyph_run.font, &glyph_run.normalized_coords)?;
    let mut font = Font::from_typeface(typeface, glyph_run.font_size);
    font.set_hinting(FontHinting::None);
    font.set_subpixel(true);
    font.set_baseline_snap(false);
    font.set_edging(Edging::AntiAlias);
    Some(font)
}

/// The glyphs of `glyph_run` Skia can draw, and each one's place from the run's origin.
pub fn glyphs_and_places(glyph_run: &GlyphRun) -> (Vec<u16>, Vec<skia_safe::Point>) {
    glyph_run
        .glyphs
        .iter()
        .filter_map(|glyph| {
            let id = u16::try_from(glyph.id).ok()?;
            Some((id, skia_safe::Point::new(glyph.place.x, glyph.place.y)))
        })
        .unzip()
}

/// Blurs `shadow` onto `canvas` as Skia's mask filter does, on whichever engine draws the canvas.
pub fn fill_shadow(canvas: &Canvas, shadow: &RoundedRectShadow) {
    let mut dropped = shadow.rect;
    dropped.origin.y += shadow.drop;
    let mut paint = fill_paint(shadow.colour);
    paint.set_mask_filter(MaskFilter::blur(
        BlurStyle::Normal,
        shadow.blur_deviation,
        true,
    ));
    canvas.save();
    canvas.clip_rrect(
        rounded_rect(shadow.rect, shadow.corner_radius),
        ClipOp::Difference,
        true,
    );
    canvas.draw_rrect(rounded_rect(dropped, shadow.corner_radius), &paint);
    canvas.restore();
}

/// Lets what is drawn on `canvas` next through only inside `rect`, with its corners rounded.
pub fn clip_to(canvas: &Canvas, rect: Rect, corner_radius: f32) {
    if corner_radius > 0.0 {
        let corner_radius = with_one_radius_at_every_corner(rect, corner_radius);
        canvas.clip_rrect(rounded_rect(rect, corner_radius), ClipOp::Intersect, true);
    } else {
        canvas.clip_rect(
            on_whole_device_pixels(canvas, skia_rect(rect)),
            ClipOp::Intersect,
            false,
        );
    }
}

/// `corner_radius`, or a hair less than half `rect`'s shorter side where it is that half. Skia rounds the rectangle's
/// sides apart from its radii on the way to device pixels, and shortens the radii of single corners where two no longer
/// fit their side, which then takes another program of the graphics card.
fn with_one_radius_at_every_corner(rect: Rect, corner_radius: f32) -> f32 {
    corner_radius.min(rect.size.width.min(rect.size.height) / 2.0 - PIXELS_LEFT_BETWEEN_CORNERS)
}

fn on_whole_device_pixels(canvas: &Canvas, rect: skia_safe::Rect) -> skia_safe::Rect {
    let to_device = canvas.local_to_device_as_3x3();
    match to_device.invert() {
        Some(to_local) if to_device.is_scale_translate() => {
            let whole_pixels = skia_safe::Rect::from(to_device.map_rect(rect).0.round());
            to_local.map_rect(whole_pixels).0
        }
        _ => rect,
    }
}

fn rounded_rect(rect: Rect, corner_radius: f32) -> RRect {
    RRect::new_rect_xy(skia_rect(rect), corner_radius, corner_radius)
}

fn skia_path(path: &Path) -> skia_safe::Path {
    let point = |point: Point| skia_safe::Point::new(point.x, point.y);
    let mut builder = PathBuilder::new();
    for step in path.steps() {
        match *step {
            PathStep::MoveTo(to) => builder.move_to(point(to)),
            PathStep::LineTo(to) => builder.line_to(point(to)),
            PathStep::CubicTo(first, second, to) => {
                builder.cubic_to(point(first), point(second), point(to))
            }
        };
    }
    builder.detach()
}

fn stroke_paint(width: f32, colour: Colour) -> Paint {
    let mut paint = fill_paint(colour);
    paint.set_style(Style::Stroke);
    paint.set_stroke_width(width);
    paint.set_stroke_cap(Cap::Round);
    paint.set_stroke_join(Join::Round);
    paint
}

const fn clear(colour: Colour) -> Colour {
    Colour { alpha: 0, ..colour }
}

fn colour4f(colour: Colour) -> Color4f {
    Color4f::from(skia_colour(colour))
}

const fn skia_colour(colour: Colour) -> Color {
    Color::from_argb(colour.alpha, colour.red, colour.green, colour.blue)
}

pub fn skia_rect(rect: Rect) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn fill_paint(colour: Colour) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(skia_colour(colour));
    paint.set_anti_alias(true);
    paint
}
