use std::collections::HashMap;
use std::sync::Arc;

use drawing::{
    Colour, DisplayItem, DisplayList, FontData, GlyphRun, Path, PathStep, RoundedRectShadow,
};
use geometry::{Point, Rect, Scale, Scaling};
use vello_cpu::kurbo::{self, Affine, Shape as _};
use vello_cpu::peniko::{self, Blob};

use crate::sbix::{self, GlyphPicture, StrikeGlyph};

/// The drawing calls vello's scenes share, on the processor and on the graphics card, which a display list is
/// turned into.
pub trait VelloCanvas {
    /// Sets the transform of what is filled next.
    fn set_transform(&mut self, transform: Affine);
    /// Fills what follows with one colour.
    fn set_paint(&mut self, colour: peniko::Color);
    /// Fills what follows with a gradient, placed in the coordinates of the transform.
    fn set_gradient(&mut self, gradient: peniko::Gradient);
    /// Fills a rectangle.
    fn fill_rect(&mut self, rect: &kurbo::Rect);
    /// Fills a closed path.
    fn fill_path(&mut self, path: &kurbo::BezPath);
    /// Fills the parts of `path` covered by its even-odd rule with `blurred`, in the colour of [`Self::set_paint`].
    fn fill_path_with_blurred_rounded_rect(
        &mut self,
        path: &kurbo::BezPath,
        blurred: &BlurredRoundedRect,
    );
    /// Strokes a path with a pen of `width`, with round ends and corners.
    fn stroke_path(&mut self, path: &kurbo::BezPath, width: f64);
    /// Draws what follows only inside a closed path, until [`Self::pop_clip`].
    fn push_clip(&mut self, path: &kurbo::BezPath);
    /// Ends the latest clip.
    fn pop_clip(&mut self);
    /// Draws what follows as one picture, laid over what is behind it at `opacity`, from 0 to 1, at
    /// [`Self::pop_opacity`].
    fn push_opacity(&mut self, opacity: f32);
    /// Ends the latest picture of [`Self::push_opacity`].
    fn pop_opacity(&mut self);
    /// Fills a run of glyphs of `font`, hinted, and gives how many were left blank because the font could not
    /// draw them.
    fn fill_glyphs(&mut self, font: &PreparedFont, glyph_run: &GlyphRun) -> usize;
    /// Draws `picture`, the picture of one glyph kept under `key` between frames, whose pixels lie from 0 to its
    /// width and height under `transform`.
    fn fill_picture(
        &mut self,
        key: PictureKey,
        picture: &Arc<vello_cpu::Pixmap>,
        transform: Affine,
    );
}

/// What tells one decoded glyph picture from another: its font, among the fonts prepared, and its strike and glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PictureKey {
    font: usize,
    glyph: StrikeGlyph,
}

/// A font as vello takes it, and whether its glyphs are pictures rather than outlines.
#[derive(Clone)]
pub struct PreparedFont {
    index: usize,
    has_sbix: bool,
    /// The font as vello takes it.
    pub vello_font: peniko::FontData,
    /// Its glyphs are pictures in a `CBDT` table, as Noto Color Emoji's are, which glifo draws and the graphics card
    /// target can draw only from its glyph atlas, and both targets draw from their atlases so as to draw them alike.
    /// Only the graphics card target reads it.
    #[cfg(feature = "graphics-card")]
    pub has_picture_glyphs: bool,
}

/// A rectangle with rounded corners, blurred as vello blurs it. Vello's edge falls off as the error function of the
/// distance over `vello_blur_deviation`: the edge of a Gaussian whose standard deviation is `vello_blur_deviation`
/// over the square root of two.
pub struct BlurredRoundedRect {
    /// Where the rectangle is, before it is blurred.
    pub rect: kurbo::Rect,
    /// The radius of each corner.
    pub corner_radius: f32,
    /// How far the blur spreads, as vello takes it.
    pub vello_blur_deviation: f32,
}

/// The fonts of the display lists drawn so far, as vello takes them, kept between frames.
#[derive(Default)]
pub struct PreparedFonts {
    fonts: Vec<(FontData, PreparedFont)>,
    pictures: HashMap<PictureKey, Option<GlyphPicture>>,
}

impl PreparedFonts {
    pub const fn len(&self) -> usize {
        self.fonts.len()
    }

    fn prepared_font(&mut self, font: &FontData) -> PreparedFont {
        if let Some((_, prepared)) = self.fonts.iter().find(|(known, _)| known == font) {
            return prepared.clone();
        }
        let prepared = PreparedFont {
            index: self.fonts.len(),
            has_sbix: sbix::has_sbix(font),
            vello_font: peniko::FontData::new(
                Blob::new(std::sync::Arc::clone(font.shared_bytes())),
                font.index(),
            ),
            #[cfg(feature = "graphics-card")]
            has_picture_glyphs: font.table(*b"CBDT").is_some(),
        };
        self.fonts.push((font.clone(), prepared.clone()));
        prepared
    }

    fn picture(&mut self, font: &FontData, key: PictureKey) -> Option<GlyphPicture> {
        self.pictures
            .entry(key)
            .or_insert_with(|| sbix::glyph_picture(font, key.glyph))
            .clone()
    }
}

/// Makes the drawing calls of `display_list` on `canvas`, at `scale`, and gives how many glyphs were left blank.
pub fn draw_display_list(
    canvas: &mut impl VelloCanvas,
    fonts: &mut PreparedFonts,
    display_list: &DisplayList,
    scale: Scale,
) -> usize {
    let scaling = Affine::scale(f64::from(scale.0));
    let skipped_glyph_count = draw_items(canvas, fonts, display_list, scaling);
    canvas.set_transform(Affine::IDENTITY);
    skipped_glyph_count
}

fn draw_items(
    canvas: &mut impl VelloCanvas,
    fonts: &mut PreparedFonts,
    display_list: &DisplayList,
    scaling: Affine,
) -> usize {
    let mut skipped_glyph_count = 0;
    for item in display_list.items() {
        match item {
            DisplayItem::FillRect { rect, colour } => {
                canvas.set_transform(scaling);
                canvas.set_paint(paint_of(*colour));
                canvas.fill_rect(&kurbo_rect(*rect));
            }
            DisplayItem::FillRectFadingDown { rect, colour } => {
                fill_rect_fading(canvas, *rect, (*colour, Fading::Down), scaling);
            }
            DisplayItem::FillRectFadingUp { rect, colour } => {
                fill_rect_fading(canvas, *rect, (*colour, Fading::Up), scaling);
            }
            DisplayItem::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => {
                canvas.set_transform(scaling);
                canvas.set_paint(paint_of(*colour));
                canvas.fill_path(&rounded_path(*rect, *corner_radius));
            }
            DisplayItem::RoundedRectShadow(shadow) => fill_shadow(canvas, shadow, scaling),
            DisplayItem::GlyphRun(glyph_run) => {
                skipped_glyph_count += fill_glyph_run(canvas, fonts, glyph_run, scaling);
            }
            DisplayItem::StrokePath {
                path,
                width,
                colour,
            } => {
                canvas.set_transform(scaling);
                canvas.set_paint(paint_of(*colour));
                canvas.stroke_path(&kurbo_path(path), f64::from(*width));
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                canvas.set_transform(scaling);
                canvas.push_clip(&rounded_path(*rect, *corner_radius));
                skipped_glyph_count += draw_items(canvas, fonts, items, scaling);
                canvas.pop_clip();
            }
            DisplayItem::Faded { opacity, items } => {
                canvas.push_opacity(f32::from(*opacity) / 255.0);
                skipped_glyph_count += draw_items(canvas, fonts, items, scaling);
                canvas.pop_opacity();
            }
            DisplayItem::Scaled { scaling: by, items } => {
                skipped_glyph_count += draw_items(canvas, fonts, items, scaling * affine_of(*by));
            }
        }
    }
    skipped_glyph_count
}

fn fill_glyph_run(
    canvas: &mut impl VelloCanvas,
    fonts: &mut PreparedFonts,
    glyph_run: &GlyphRun,
    scaling: Affine,
) -> usize {
    let font = fonts.prepared_font(&glyph_run.font);
    if font.has_sbix {
        return fill_glyph_pictures(canvas, fonts, glyph_run, scaling);
    }
    let origin = (f64::from(glyph_run.origin.x), f64::from(glyph_run.origin.y));
    canvas.set_transform(scaling * Affine::translate(origin));
    canvas.set_paint(paint_of(glyph_run.colour));
    canvas.fill_glyphs(&font, glyph_run)
}

const PICTURE_BELOW_BASELINE: f64 = 1.0 / 8.0;

fn fill_glyph_pictures(
    canvas: &mut impl VelloCanvas,
    fonts: &mut PreparedFonts,
    glyph_run: &GlyphRun,
    scaling: Affine,
) -> usize {
    let font_index = fonts.prepared_font(&glyph_run.font).index;
    let font_size = f64::from(glyph_run.font_size);
    let device_pixels_per_em = font_size * scaling.as_coeffs()[0].abs();
    let mut skipped_glyph_count = 0;
    for glyph in &glyph_run.glyphs {
        let picture = sbix::strike_for(
            &glyph_run.font,
            glyph.id,
            geometry::pixels_from_f64(device_pixels_per_em),
        )
        .and_then(|glyph| {
            let key = PictureKey {
                font: font_index,
                glyph,
            };
            Some((key, fonts.picture(&glyph_run.font, key)?))
        });
        let Some((key, picture)) = picture else {
            skipped_glyph_count += 1;
            continue;
        };
        let to_em = font_size / f64::from(picture.strike_pixels_per_em);
        let height = f64::from(picture.pixmap.height());
        let width = f64::from(picture.pixmap.width());
        let place = kurbo::Vec2::new(
            f64::from(glyph_run.origin.x + glyph.place.x),
            f64::from(glyph_run.origin.y + glyph.place.y),
        );
        let mut transform = scaling
            * Affine::translate(place)
            * Affine::translate((0.0, font_size * PICTURE_BELOW_BASELINE))
            * Affine::scale(to_em)
            * Affine::translate((
                f64::from(picture.origin_offset_x),
                -f64::from(picture.origin_offset_y) - height,
            ));
        if picture.mirrored {
            transform =
                transform * Affine::translate((width, 0.0)) * Affine::scale_non_uniform(-1.0, 1.0);
        }
        canvas.fill_picture(key, &picture.pixmap, transform);
    }
    skipped_glyph_count
}

/// The image paint that draws a glyph's picture, sampled as vello samples a bitmap glyph.
pub const fn picture_paint(image: vello_cpu::ImageSource) -> vello_cpu::Image {
    vello_cpu::Image {
        image,
        sampler: peniko::ImageSampler {
            x_extend: peniko::Extend::Pad,
            y_extend: peniko::Extend::Pad,
            quality: peniko::ImageQuality::Medium,
            alpha: 1.0,
        },
    }
}

fn affine_of(scaling: Scaling) -> Affine {
    let about = kurbo::Vec2::new(f64::from(scaling.about.x), f64::from(scaling.about.y));
    Affine::translate(about) * Affine::scale(f64::from(scaling.factor)) * Affine::translate(-about)
}

fn fill_shadow(canvas: &mut impl VelloCanvas, shadow: &RoundedRectShadow, scaling: Affine) {
    let dropped = kurbo_rect(shadow.rect) + kurbo::Vec2::new(0.0, f64::from(shadow.drop));
    let reach = f64::from(shadow.blur_deviation) * SHADOW_REACH_IN_DEVIATIONS;
    let mut outside_the_rect = dropped.inflate(reach, reach).to_path(0.0);
    outside_the_rect.extend(&rounded_path(shadow.rect, shadow.corner_radius));
    canvas.set_transform(scaling);
    canvas.set_paint(paint_of(shadow.colour));
    canvas.fill_path_with_blurred_rounded_rect(
        &outside_the_rect,
        &BlurredRoundedRect {
            rect: dropped,
            corner_radius: shadow.corner_radius,
            vello_blur_deviation: shadow.blur_deviation * std::f32::consts::SQRT_2,
        },
    );
}

fn rounded_path(rect: Rect, corner_radius: f32) -> kurbo::BezPath {
    kurbo::RoundedRect::from_rect(kurbo_rect(rect), f64::from(corner_radius))
        .to_path(ROUNDED_CORNER_TOLERANCE)
}

fn kurbo_path(path: &Path) -> kurbo::BezPath {
    let point = |point: Point| kurbo::Point::new(f64::from(point.x), f64::from(point.y));
    let mut bez_path = kurbo::BezPath::new();
    for step in path.steps() {
        match *step {
            PathStep::MoveTo(to) => bez_path.move_to(point(to)),
            PathStep::LineTo(to) => bez_path.line_to(point(to)),
            PathStep::CubicTo(first, second, to) => {
                bez_path.curve_to(point(first), point(second), point(to));
            }
        }
    }
    bez_path
}

/// The glyphs of `glyph_run`, as vello takes them.
pub fn vello_glyphs(glyph_run: &GlyphRun) -> impl Iterator<Item = vello_cpu::Glyph> + Clone + '_ {
    glyph_run.glyphs.iter().map(|glyph| vello_cpu::Glyph {
        id: glyph.id,
        x: glyph.place.x,
        y: glyph.place.y,
    })
}

fn kurbo_rect(rect: Rect) -> kurbo::Rect {
    kurbo::Rect::new(
        f64::from(rect.origin.x),
        f64::from(rect.origin.y),
        f64::from(rect.origin.x + rect.size.width),
        f64::from(rect.origin.y + rect.size.height),
    )
}

#[derive(Clone, Copy)]
enum Fading {
    Down,
    Up,
}

fn fill_rect_fading(
    canvas: &mut impl VelloCanvas,
    rect: Rect,
    (colour, fading): (Colour, Fading),
    scaling: Affine,
) {
    let x = f64::from(rect.origin.x);
    let top = f64::from(rect.origin.y);
    let bottom = top + f64::from(rect.size.height);
    let clear = Colour { alpha: 0, ..colour };
    let stops = match fading {
        Fading::Down => [paint_of(colour), paint_of(clear)],
        Fading::Up => [paint_of(clear), paint_of(colour)],
    };
    canvas.set_transform(scaling);
    canvas.set_gradient(
        peniko::Gradient::new_linear((x, top), (x, bottom)).with_stops(stops.as_slice()),
    );
    canvas.fill_rect(&kurbo_rect(rect));
}

const ROUNDED_CORNER_TOLERANCE: f64 = 0.01;
const SHADOW_REACH_IN_DEVIATIONS: f64 = 3.0;

const fn paint_of(colour: Colour) -> peniko::Color {
    peniko::Color::from_rgba8(colour.red, colour.green, colour.blue, colour.alpha)
}
