//! The tiles of the atlas: glyphs, paths and shadows, each rasterised once on the processor by Skia, so that text has
//! the very pixels Skia gives it.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use drawing::{GlyphRun, Path, PathStep, RoundedRectShadow};
use skia_safe::font::Edging;
use skia_safe::paint::{Cap, Join, Style};
use skia_safe::{
    BlurStyle, Canvas, ClipOp, Color, Font, FontHinting, ImageInfo, MaskFilter, Matrix, Paint,
    PathBuilder, RRect,
};

use crate::shapes::Placed;
use crate::typefaces::Typefaces;

pub const ATLAS_SIDE: u16 = 2048;

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub place: [f32; 2],
    pub size: [f32; 2],
    pub offset: [f32; 2],
    pub in_colour: bool,
}

/// Pixels made for a tile, to copy into an atlas's texture before the frame is drawn.
pub struct NewPixels {
    pub in_colour: bool,
    pub at: [usize; 2],
    pub size: [usize; 2],
    pub row_bytes: usize,
    pub pixels: Vec<u8>,
}

#[derive(Default)]
struct Shelves {
    left: u16,
    top: u16,
    height: u16,
}

impl Shelves {
    fn place(&mut self, width: u16, height: u16) -> Option<[u16; 2]> {
        if self.left + width > ATLAS_SIDE {
            self.top += self.height;
            self.left = 0;
            self.height = 0;
        }
        if width > ATLAS_SIDE || self.top + height > ATLAS_SIDE {
            return None;
        }
        let at = [self.left, self.top];
        self.left += width;
        self.height = self.height.max(height);
        Some(at)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    strike: u32,
    glyph: u16,
    place_in_pixel: u8,
}

pub struct Strike {
    number: u32,
    font: Font,
    scale: f32,
    colour: Color,
    in_colour: bool,
}

pub struct Tiles {
    typefaces: Typefaces,
    masks: Shelves,
    images: Shelves,
    strikes: Vec<(StrikeKey, u32)>,
    glyphs: HashMap<GlyphKey, Option<Tile>, std::hash::BuildHasherDefault<QuickHasher>>,
    others: HashMap<u64, Option<Tile>>,
    pub new_pixels: Vec<NewPixels>,
    pub full: bool,
}

/// A hasher for the small whole-number keys of glyphs.
#[derive(Default)]
struct QuickHasher(u64);
impl Hasher for QuickHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }
    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }
    fn write_u16(&mut self, value: u16) {
        self.write_u64(u64::from(value));
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

#[derive(Clone, PartialEq)]
struct StrikeKey {
    font: drawing::FontData,
    coords: Vec<i16>,
    size: f32,
    scale: f32,
    colour: [u8; 3],
}

const REACH: f32 = 2.0;

impl Tiles {
    pub fn new() -> Self {
        Self {
            #[cfg(feature = "metal-device")]
            typefaces: Typefaces::of_the_platform(),
            #[cfg(not(feature = "metal-device"))]
            typefaces: Typefaces::default(),
            masks: Shelves::default(),
            images: Shelves::default(),
            strikes: Vec::new(),
            glyphs: HashMap::default(),
            others: HashMap::new(),
            new_pixels: Vec::new(),
            full: false,
        }
    }

    pub fn strike(&mut self, run: &GlyphRun, scale: f32) -> Option<Strike> {
        let typeface = self.typefaces.typeface(&run.font, &run.normalized_coords)?;
        let colour = [run.colour.red, run.colour.green, run.colour.blue];
        let known = |key: &StrikeKey| {
            key.font == run.font
                && key.coords == run.normalized_coords
                && key.size == run.font_size
                && key.scale == scale
                && key.colour == colour
        };
        let number = match self.strikes.iter().find(|(key, _)| known(key)) {
            Some((_, number)) => *number,
            None => {
                let number = u32::try_from(self.strikes.len()).ok()?;
                let key = StrikeKey {
                    font: run.font.clone(),
                    coords: run.normalized_coords.clone(),
                    size: run.font_size,
                    scale,
                    colour,
                };
                self.strikes.push((key, number));
                number
            }
        };
        let mut font = Font::from_typeface(typeface, run.font_size);
        font.set_hinting(FontHinting::None);
        font.set_subpixel(true);
        font.set_baseline_snap(false);
        font.set_edging(Edging::AntiAlias);
        Some(Strike {
            number,
            font,
            scale,
            colour: Color::from_rgb(colour[0], colour[1], colour[2]),
            in_colour: run.font.table(*b"sbix").is_some() || run.font.table(*b"CBDT").is_some(),
        })
    }

    pub fn glyph(
        &mut self,
        strike: &mut Strike,
        glyph: u32,
        x: f32,
        y: f32,
    ) -> Option<(Tile, [f32; 2])> {
        let glyph = u16::try_from(glyph).ok()?;
        let (x, y) = (x + 0.125, y + 0.125);
        let at = [x.floor(), y.floor()];
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let quarters = (((x - at[0]) * 4.0) as u8, ((y - at[1]) * 4.0) as u8);
        let key = GlyphKey {
            strike: strike.number,
            glyph,
            place_in_pixel: quarters.0 | quarters.1 << 2,
        };
        if let Some(tile) = self.glyphs.get(&key) {
            return tile.map(|tile| (tile, at));
        }
        let mut bounds = [skia_safe::Rect::default()];
        strike.font.get_bounds(&[glyph], &mut bounds, None);
        let bounds = bounds[0];
        let tile = if bounds.is_empty() {
            None
        } else {
            let offset = [
                (bounds.left * strike.scale - REACH).floor(),
                (bounds.top * strike.scale - REACH).floor(),
            ];
            let size = [
                (bounds.right * strike.scale + REACH + 1.0).ceil() - offset[0],
                (bounds.bottom * strike.scale + REACH + 1.0).ceil() - offset[1],
            ];
            self.rasterised(size, offset, strike.in_colour, |canvas| {
                let mut paint = Paint::default();
                paint.set_color(strike.colour);
                paint.set_anti_alias(true);
                let place = (
                    f32::from(quarters.0) / 4.0 - offset[0],
                    f32::from(quarters.1) / 4.0 - offset[1],
                );
                canvas.translate(place);
                canvas.scale((strike.scale, strike.scale));
                canvas.draw_glyphs_at(
                    &[glyph],
                    [skia_safe::Point::default()].as_slice(),
                    (0.0, 0.0),
                    &strike.font,
                    &paint,
                );
            })
        };
        self.glyphs.insert(key, tile);
        tile.map(|tile| (tile, at))
    }

    pub fn path(
        &mut self,
        path: &Path,
        width: Option<f32>,
        placed: &Placed,
    ) -> Option<(Tile, [f32; 2])> {
        let mut builder = PathBuilder::new();
        let point = |point: geometry::Point| skia_safe::Point::new(point.x, point.y);
        for step in path.steps() {
            match *step {
                PathStep::MoveTo(to) => builder.move_to(point(to)),
                PathStep::LineTo(to) => builder.line_to(point(to)),
                PathStep::CubicTo(first, second, to) => {
                    builder.cubic_to(point(first), point(second), point(to))
                }
            };
        }
        let path = builder.detach();
        let [a, b, c, d, e, f] = placed.matrix;
        let matrix = Matrix::new_all(a, c, e, b, d, f, 0.0, 0.0, 1.0);
        let reach = width.unwrap_or(0.0) / 2.0;
        let bounds = matrix.map_rect(path.bounds().with_outset((reach, reach))).0;
        let at = [bounds.left.floor() - 1.0, bounds.top.floor() - 1.0];
        let size = [
            bounds.right.ceil() + 1.0 - at[0],
            bounds.bottom.ceil() + 1.0 - at[1],
        ];
        let mut hasher = std::hash::DefaultHasher::new();
        for value in [a, b, c, d, e - at[0], f - at[1], width.unwrap_or(-1.0)] {
            #[expect(clippy::cast_possible_truncation)]
            ((value * 256.0).round() as i64).hash(&mut hasher);
        }
        for point in path.points() {
            point.x.to_bits().hash(&mut hasher);
            point.y.to_bits().hash(&mut hasher);
        }
        let key = hasher.finish();
        if let Some(tile) = self.others.get(&key) {
            return tile.map(|tile| (tile, at));
        }
        let tile = self.rasterised(size, [0.0; 2], false, |canvas| {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            if let Some(width) = width {
                paint.set_style(Style::Stroke);
                paint.set_stroke_width(width);
                paint.set_stroke_cap(Cap::Round);
                paint.set_stroke_join(Join::Round);
            }
            canvas.translate((-at[0], -at[1]));
            canvas.concat(&matrix);
            canvas.draw_path(&path, &paint);
        });
        self.others.insert(key, tile);
        tile.map(|tile| (tile, at))
    }

    /// The shadow as up to nine pieces of one small tile, whose edges are stretched.
    pub fn shadow(&mut self, shadow: &RoundedRectShadow, placed: &Placed) -> Vec<(Tile, [f32; 4])> {
        let scale = placed.scale();
        let whole = placed.rect(shadow.rect).map(f32::round);
        let reach = (shadow.blur_deviation * scale * 3.0 + shadow.drop.abs() * scale).ceil() + 1.0;
        let edge = (shadow.corner_radius * scale).ceil() + reach;
        let length = |axis: usize| (whole[axis + 2] - whole[axis]).min(2.0 * edge + 1.0);
        let (width, height) = (length(0), length(1));
        let mut hasher = std::hash::DefaultHasher::new();
        for value in [
            shadow.corner_radius,
            shadow.drop,
            shadow.blur_deviation,
            scale,
            width,
            height,
            7.0,
        ] {
            value.to_bits().hash(&mut hasher);
        }
        let key = hasher.finish();
        let tile = match self.others.get(&key) {
            Some(tile) => *tile,
            None => {
                let size = [width + 2.0 * reach, height + 2.0 * reach];
                let tile = self.rasterised(size, [0.0; 2], false, |canvas| {
                    let radius = shadow.corner_radius * scale;
                    let rect = skia_safe::Rect::from_xywh(reach, reach, width, height);
                    let mut paint = Paint::default();
                    paint.set_anti_alias(true);
                    paint.set_mask_filter(MaskFilter::blur(
                        BlurStyle::Normal,
                        shadow.blur_deviation * scale,
                        true,
                    ));
                    canvas.clip_rrect(
                        RRect::new_rect_xy(rect, radius, radius),
                        ClipOp::Difference,
                        true,
                    );
                    let dropped = rect.with_offset((0.0, shadow.drop * scale));
                    canvas.draw_rrect(RRect::new_rect_xy(dropped, radius, radius), &paint);
                });
                self.others.insert(key, tile);
                tile
            }
        };
        let Some(tile) = tile else { return Vec::new() };
        let pieces = |axis: usize| {
            let (start, end, inside) = (
                whole[axis] - reach,
                whole[axis + 2] + reach,
                tile.size[axis],
            );
            if (end - start - inside).abs() < 0.5 {
                return vec![(0.0, inside, start, end)];
            }
            let half = (inside / 2.0).floor();
            vec![
                (0.0, half, start, start + half),
                (half, half + 1.0, start + half, end - (inside - half - 1.0)),
                (half + 1.0, inside, end - (inside - half - 1.0), end),
            ]
        };
        let mut drawn = Vec::with_capacity(9);
        for (row, (top, bottom, from, to)) in pieces(1).into_iter().enumerate() {
            for (column, (left, right, start, end)) in pieces(0).into_iter().enumerate() {
                if (row, column) == (1, 1) {
                    continue;
                }
                drawn.push((
                    Tile {
                        place: [tile.place[0] + left, tile.place[1] + top],
                        size: [right - left, bottom - top],
                        ..tile
                    },
                    [start, from, end, to],
                ));
            }
        }
        drawn
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn rasterised(
        &mut self,
        size: [f32; 2],
        offset: [f32; 2],
        in_colour: bool,
        draw: impl FnOnce(&Canvas),
    ) -> Option<Tile> {
        let (width, height) = (size[0].max(1.0) as u16, size[1].max(1.0) as u16);
        let shelves = if in_colour {
            &mut self.images
        } else {
            &mut self.masks
        };
        let Some(at) = shelves.place(width, height) else {
            self.full = true;
            return None;
        };
        let dimensions = (i32::from(width), i32::from(height));
        let info = if in_colour {
            ImageInfo::new(
                dimensions,
                skia_safe::ColorType::BGRA8888,
                skia_safe::AlphaType::Premul,
                None,
            )
        } else {
            ImageInfo::new_a8(dimensions)
        };
        let mut surface = skia_safe::surfaces::raster(&info, None, None)?;
        draw(surface.canvas());
        let pixmap = surface.peek_pixels()?;
        let row_bytes = pixmap.row_bytes();
        self.new_pixels.push(NewPixels {
            in_colour,
            at: at.map(usize::from),
            size: [usize::from(width), usize::from(height)],
            row_bytes,
            pixels: pixmap.bytes()?.to_vec(),
        });
        Some(Tile {
            place: at.map(f32::from),
            size: [f32::from(width), f32::from(height)],
            offset,
            in_colour,
        })
    }
}
