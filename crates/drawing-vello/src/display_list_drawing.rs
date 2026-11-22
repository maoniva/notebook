use drawing::{
    Colour, DisplayItem, DisplayList, FontData, GlyphRun, Path, PathStep, RoundedRectShadow,
};
use geometry::{Point, Rect, Scale, Scaling};
use vello_cpu::kurbo::{self, Affine, Shape as _};
use vello_cpu::peniko::{self, Blob};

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
}

/// A font as vello takes it, and whether its glyphs are pictures rather than outlines.
#[derive(Clone)]
pub struct PreparedFont {
    /// The font as vello takes it.
    pub vello_font: peniko::FontData,
    /// Its glyphs are pictures, as a colour emoji font's are in its `CBDT` or `sbix` table, which the graphics card
    /// target can draw only from its glyph atlas.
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
            vello_font: peniko::FontData::new(
                Blob::new(std::sync::Arc::clone(font.shared_bytes())),
                font.index(),
            ),
            has_picture_glyphs: has_picture_glyph_table(font.bytes(), font.index()),
        };
        self.fonts.push((font.clone(), prepared.clone()));
        prepared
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
                fill_rect_fading_down(canvas, *rect, *colour, scaling);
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
    let origin = (f64::from(glyph_run.origin.x), f64::from(glyph_run.origin.y));
    canvas.set_transform(scaling * Affine::translate(origin));
    canvas.set_paint(paint_of(glyph_run.colour));
    canvas.fill_glyphs(&font, glyph_run)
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

fn fill_rect_fading_down(
    canvas: &mut impl VelloCanvas,
    rect: Rect,
    colour: Colour,
    scaling: Affine,
) {
    let x = f64::from(rect.origin.x);
    let top = f64::from(rect.origin.y);
    let bottom = top + f64::from(rect.size.height);
    let clear = Colour { alpha: 0, ..colour };
    canvas.set_transform(scaling);
    canvas.set_gradient(
        peniko::Gradient::new_linear((x, top), (x, bottom))
            .with_stops([paint_of(colour), paint_of(clear)].as_slice()),
    );
    canvas.fill_rect(&kurbo_rect(rect));
}

const ROUNDED_CORNER_TOLERANCE: f64 = 0.01;
const SHADOW_REACH_IN_DEVIATIONS: f64 = 3.0;

const fn paint_of(colour: Colour) -> peniko::Color {
    peniko::Color::from_rgba8(colour.red, colour.green, colour.blue, colour.alpha)
}

const PICTURE_GLYPH_TABLES: [&[u8; 4]; 2] = [b"CBDT", b"sbix"];

fn has_picture_glyph_table(font_file: &[u8], index: u32) -> bool {
    let read_u32 = |at: usize| {
        font_file
            .get(at..at + 4)
            .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
    };
    let font_start = if font_file.starts_with(b"ttcf") {
        read_u32(12 + 4 * index as usize)
    } else {
        Some(0)
    };
    let Some(font_start) = font_start else {
        return false;
    };
    let table_count = font_file
        .get(font_start + 4..font_start + 6)
        .map_or(0, |bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]])));
    (0..table_count).any(|table| {
        let record = font_start + 12 + 16 * table;
        font_file
            .get(record..record + 4)
            .is_some_and(|tag| PICTURE_GLYPH_TABLES.iter().any(|picture| tag == &picture[..]))
    })
}
