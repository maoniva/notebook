use drawing::RoundedRectShadow;
use geometry::{pixels_from_whole, whole_pixels_at_most};
use skia_safe::{
    AlphaType, BlurStyle, Canvas, ClipOp, Color, FilterMode, IRect, ISize, Image, ImageInfo,
    MaskFilter, Matrix, Paint, RRect, SamplingOptions, canvas::SrcRectConstraint,
};

const SHADOW_IMAGES_KEPT: usize = 16;
const BLUR_DEVIATIONS_TO_CLEAR: f32 = 3.0;

/// The images of rounded rectangles' shadows drawn so far, kept between frames, each blurred on the processor in
/// device pixels and cut into up to nine pieces, whose edges and middle are stretched to the shadow's size.
///
/// A blur on the graphics card compiles several programs, a mask, two passes of a Gaussian and a clip, which on
/// Metal hold the main thread for about 0.3 s the first time after an install; drawing an image compiles one
/// program. Only the most recent few images are kept.
#[derive(Default)]
pub struct ShadowImages {
    kept: Vec<(ShadowImageKey, Image)>,
}

impl std::fmt::Debug for ShadowImages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShadowImages")
            .field("kept", &self.kept.len())
            .finish()
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ShadowImageKey {
    corner_radius: f32,
    drop: f32,
    blur_deviation: f32,
    colour: Color,
    horizontal: AxisSlices,
    vertical: AxisSlices,
}

#[derive(Clone, Copy, PartialEq)]
struct AxisSlices {
    margin_before: i32,
    margin_after: i32,
    image_span: i32,
    drawn_span: i32,
    rect_start_inside: f32,
    rect_end_inside: f32,
}

impl AxisSlices {
    fn new(start: f32, end: f32, margin_before: i32, margin_after: i32, cap: i32) -> Self {
        let whole_start = whole_pixels_at_most(start);
        let whole_end = whole_pixels_at_least(end);
        let drawn_span = whole_end - whole_start;
        let image_span = drawn_span.min(2 * cap + 1);
        Self {
            margin_before,
            margin_after,
            image_span,
            drawn_span,
            rect_start_inside: start - pixels_from_whole(whole_start),
            rect_end_inside: pixels_from_whole(whole_end) - end,
        }
    }

    fn rect_in_image(self) -> (f32, f32) {
        (
            pixels_from_whole(self.margin_before) + self.rect_start_inside,
            pixels_from_whole(self.margin_before + self.image_span) - self.rect_end_inside,
        )
    }

    const fn image_length(self) -> i32 {
        self.margin_before + self.image_span + self.margin_after
    }

    fn pieces(self) -> Vec<ImagePiece> {
        let length = self.image_length();
        if self.image_span == self.drawn_span {
            return vec![ImagePiece {
                in_image: (0, length),
                drawn: (0, length),
            }];
        }
        let middle = self.margin_before + self.image_span / 2;
        let stretched = self.drawn_span - self.image_span + 1;
        vec![
            ImagePiece {
                in_image: (0, middle),
                drawn: (0, middle),
            },
            ImagePiece {
                in_image: (middle, middle + 1),
                drawn: (middle, middle + stretched),
            },
            ImagePiece {
                in_image: (middle + 1, length),
                drawn: (middle + stretched, length + stretched - 1),
            },
        ]
    }
}

#[derive(Clone, Copy)]
struct ImagePiece {
    in_image: (i32, i32),
    drawn: (i32, i32),
}

impl ShadowImages {
    /// Draws `shadow` onto `canvas` from its image, made on the processor the first time, when the canvas's matrix
    /// only scales evenly and moves; returns false, drawing nothing, otherwise.
    pub fn draw(&mut self, canvas: &Canvas, shadow: &RoundedRectShadow) -> bool {
        let matrix = canvas.local_to_device_as_3x3();
        let scale = matrix.scale_x();
        if !matrix.is_scale_translate()
            || scale <= 0.0
            || (scale - matrix.scale_y()).abs() > f32::EPSILON * scale
        {
            return false;
        }
        let key = shadow_image_key(&matrix, scale, shadow);
        let Some(image) = self.image(key) else {
            return false;
        };
        let device_rect = matrix.map_rect(shadow_rect(shadow)).0;
        let left = whole_pixels_at_most(device_rect.left) - key.horizontal.margin_before;
        let top = whole_pixels_at_most(device_rect.top) - key.vertical.margin_before;
        let paint = Paint::default();
        let sampling = SamplingOptions::from(FilterMode::Nearest);
        canvas.save();
        canvas.reset_matrix();
        for row in key.vertical.pieces() {
            for column in key.horizontal.pieces() {
                let from = IRect::new(
                    column.in_image.0,
                    row.in_image.0,
                    column.in_image.1,
                    row.in_image.1,
                );
                let to = IRect::new(
                    left + column.drawn.0,
                    top + row.drawn.0,
                    left + column.drawn.1,
                    top + row.drawn.1,
                );
                canvas.draw_image_rect_with_sampling_options(
                    &image,
                    Some((&skia_safe::Rect::from(from), SrcRectConstraint::Fast)),
                    skia_safe::Rect::from(to),
                    sampling,
                    &paint,
                );
            }
        }
        canvas.restore();
        true
    }

    fn image(&mut self, key: ShadowImageKey) -> Option<Image> {
        if let Some(at) = self.kept.iter().position(|(kept, _)| *kept == key) {
            let found = self.kept.remove(at);
            let image = found.1.clone();
            self.kept.push(found);
            return Some(image);
        }
        let image = shadow_image(key)?;
        if self.kept.len() == SHADOW_IMAGES_KEPT {
            self.kept.remove(0);
        }
        self.kept.push((key, image.clone()));
        Some(image)
    }
}

fn shadow_rect(shadow: &RoundedRectShadow) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(
        shadow.rect.origin.x,
        shadow.rect.origin.y,
        shadow.rect.size.width,
        shadow.rect.size.height,
    )
}

fn whole_pixels_at_least(length: f32) -> i32 {
    -whole_pixels_at_most(-length)
}

fn shadow_image_key(matrix: &Matrix, scale: f32, shadow: &RoundedRectShadow) -> ShadowImageKey {
    let device_rect = matrix.map_rect(shadow_rect(shadow)).0;
    let corner_radius = shadow.corner_radius * scale;
    let drop = shadow.drop * scale;
    let blur_deviation = shadow.blur_deviation * scale;
    let spread = whole_pixels_at_least(blur_deviation * BLUR_DEVIATIONS_TO_CLEAR) + 1;
    let corner = whole_pixels_at_least(corner_radius);
    let drop_pixels = whole_pixels_at_least(drop).max(0);
    ShadowImageKey {
        corner_radius,
        drop,
        blur_deviation,
        colour: Color::from_argb(
            shadow.colour.alpha,
            shadow.colour.red,
            shadow.colour.green,
            shadow.colour.blue,
        ),
        horizontal: AxisSlices::new(
            device_rect.left,
            device_rect.right,
            spread,
            spread,
            corner + spread,
        ),
        vertical: AxisSlices::new(
            device_rect.top,
            device_rect.bottom,
            spread,
            spread + drop_pixels,
            corner + spread + drop_pixels,
        ),
    }
}

fn shadow_image(key: ShadowImageKey) -> Option<Image> {
    let size = ISize::new(key.horizontal.image_length(), key.vertical.image_length());
    let info = ImageInfo::new_n32(size, AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    let (left, right) = key.horizontal.rect_in_image();
    let (top, bottom) = key.vertical.rect_in_image();
    let rect = skia_safe::Rect::new(left, top, right, bottom);
    let dropped = rect.with_offset((0.0, key.drop));
    let mut paint = Paint::default();
    paint.set_color(key.colour);
    paint.set_anti_alias(true);
    paint.set_mask_filter(MaskFilter::blur(
        BlurStyle::Normal,
        key.blur_deviation,
        true,
    ));
    canvas.clip_rrect(
        RRect::new_rect_xy(rect, key.corner_radius, key.corner_radius),
        ClipOp::Difference,
        true,
    );
    canvas.draw_rrect(
        RRect::new_rect_xy(dropped, key.corner_radius, key.corner_radius),
        &paint,
    );
    Some(surface.image_snapshot())
}
