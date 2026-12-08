use drawing::{Colour, RoundedRectShadow};
use geometry::{Point, Rect, Size, pixels_from_whole, whole_pixels_at_least, whole_pixels_at_most};
use skia_safe::{
    AlphaType, Canvas, Color, FilterMode, IRect, ISize, Image, ImageInfo, Matrix, Paint,
    SamplingOptions, canvas::SrcRectConstraint,
};

use crate::display_list_drawing::{fill_shadow, skia_rect};

const SHADOW_IMAGES_KEPT: usize = 16;
const BLUR_DEVIATIONS_TO_CLEAR: f32 = 3.0;

/// The images of rounded rectangles' shadows drawn so far, kept between frames, each blurred on the processor in
/// device pixels and cut into up to nine pieces, whose edges and middle are stretched to the shadow's size.
///
/// A blur on the graphics card compiles several programs, a mask, two passes of a Gaussian and a clip; drawing an
/// image compiles one. An image is kept for a shadow's colour, corner radius, drop and blur at the device scale, the
/// fractions of a device pixel its rectangle's edges lie at, and its length along an axis too short to stretch.
/// Only the most recent few images are kept.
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
    colour: Colour,
    horizontal: AxisInImage,
    vertical: AxisInImage,
}

#[derive(Clone, Copy, PartialEq)]
struct AxisInImage {
    margin_before: i32,
    margin_after: i32,
    rect_pixels: i32,
    rect_start_inside: f32,
    rect_end_inside: f32,
}

#[derive(Clone, Copy)]
struct AxisPlacement {
    in_image: AxisInImage,
    rect_pixels_drawn: i32,
}

#[derive(Clone, Copy)]
struct PixelRun {
    start: i32,
    end: i32,
}

#[derive(Clone, Copy)]
struct ImagePiece {
    in_image: PixelRun,
    drawn: PixelRun,
}

struct AxisRoom {
    margin_before: i32,
    margin_after: i32,
    unstretched_either_side: i32,
}

struct RectInImage {
    start: f32,
    end: f32,
}

struct ShadowPlacement {
    key: ShadowImageKey,
    horizontal: AxisPlacement,
    vertical: AxisPlacement,
}

impl AxisPlacement {
    fn new(start: f32, end: f32, room: &AxisRoom) -> Self {
        let whole_start = whole_pixels_at_most(start);
        let whole_end = whole_pixels_at_least(end);
        let rect_pixels_drawn = whole_end - whole_start;
        Self {
            in_image: AxisInImage {
                margin_before: room.margin_before,
                margin_after: room.margin_after,
                rect_pixels: rect_pixels_drawn.min(2 * room.unstretched_either_side + 1),
                rect_start_inside: start - pixels_from_whole(whole_start),
                rect_end_inside: pixels_from_whole(whole_end) - end,
            },
            rect_pixels_drawn,
        }
    }

    fn pieces(self) -> Vec<ImagePiece> {
        let axis = self.in_image;
        let length = axis.image_length();
        let run = |start, end| PixelRun { start, end };
        if axis.rect_pixels == self.rect_pixels_drawn {
            return vec![ImagePiece {
                in_image: run(0, length),
                drawn: run(0, length),
            }];
        }
        let middle = axis.margin_before + axis.rect_pixels / 2;
        let stretched = self.rect_pixels_drawn - axis.rect_pixels + 1;
        vec![
            ImagePiece {
                in_image: run(0, middle),
                drawn: run(0, middle),
            },
            ImagePiece {
                in_image: run(middle, middle + 1),
                drawn: run(middle, middle + stretched),
            },
            ImagePiece {
                in_image: run(middle + 1, length),
                drawn: run(middle + stretched, length + stretched - 1),
            },
        ]
    }
}

impl AxisInImage {
    fn rect_in_image(self) -> RectInImage {
        RectInImage {
            start: pixels_from_whole(self.margin_before) + self.rect_start_inside,
            end: pixels_from_whole(self.margin_before + self.rect_pixels) - self.rect_end_inside,
        }
    }

    const fn image_length(self) -> i32 {
        self.margin_before + self.rect_pixels + self.margin_after
    }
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
        let placement = shadow_placement(&matrix, scale, shadow);
        let Some(image) = self.image(placement.key) else {
            return false;
        };
        let device_rect = matrix.map_rect(skia_rect(shadow.rect)).0;
        let left = whole_pixels_at_most(device_rect.left) - placement.key.horizontal.margin_before;
        let top = whole_pixels_at_most(device_rect.top) - placement.key.vertical.margin_before;
        let paint = Paint::default();
        let sampling = SamplingOptions::from(FilterMode::Nearest);
        canvas.save();
        canvas.reset_matrix();
        for row in placement.vertical.pieces() {
            for column in placement.horizontal.pieces() {
                let from = IRect::new(
                    column.in_image.start,
                    row.in_image.start,
                    column.in_image.end,
                    row.in_image.end,
                );
                let to = IRect::new(
                    left + column.drawn.start,
                    top + row.drawn.start,
                    left + column.drawn.end,
                    top + row.drawn.end,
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

fn shadow_placement(matrix: &Matrix, scale: f32, shadow: &RoundedRectShadow) -> ShadowPlacement {
    let device_rect = matrix.map_rect(skia_rect(shadow.rect)).0;
    let corner_radius = shadow.corner_radius * scale;
    let drop = shadow.drop * scale;
    let blur_deviation = shadow.blur_deviation * scale;
    let blur_reach = whole_pixels_at_least(blur_deviation * BLUR_DEVIATIONS_TO_CLEAR) + 1;
    let corner_pixels = whole_pixels_at_least(corner_radius);
    let drop_pixels = whole_pixels_at_least(drop.abs());
    let (drop_above, drop_below) = if drop < 0.0 {
        (drop_pixels, 0)
    } else {
        (0, drop_pixels)
    };
    let horizontal = AxisPlacement::new(
        device_rect.left,
        device_rect.right,
        &AxisRoom {
            margin_before: blur_reach,
            margin_after: blur_reach,
            unstretched_either_side: corner_pixels + blur_reach,
        },
    );
    let vertical = AxisPlacement::new(
        device_rect.top,
        device_rect.bottom,
        &AxisRoom {
            margin_before: blur_reach + drop_above,
            margin_after: blur_reach + drop_below,
            unstretched_either_side: corner_pixels + blur_reach + drop_pixels,
        },
    );
    ShadowPlacement {
        key: ShadowImageKey {
            corner_radius,
            drop,
            blur_deviation,
            colour: shadow.colour,
            horizontal: horizontal.in_image,
            vertical: vertical.in_image,
        },
        horizontal,
        vertical,
    }
}

fn shadow_image(key: ShadowImageKey) -> Option<Image> {
    let size = ISize::new(key.horizontal.image_length(), key.vertical.image_length());
    let info = ImageInfo::new_n32(size, AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    let horizontal = key.horizontal.rect_in_image();
    let vertical = key.vertical.rect_in_image();
    fill_shadow(
        canvas,
        &RoundedRectShadow {
            rect: Rect::new(
                Point::new(horizontal.start, vertical.start),
                Size::new(
                    horizontal.end - horizontal.start,
                    vertical.end - vertical.start,
                ),
            ),
            corner_radius: key.corner_radius,
            drop: key.drop,
            blur_deviation: key.blur_deviation,
            colour: key.colour,
        },
    );
    Some(surface.image_snapshot())
}
