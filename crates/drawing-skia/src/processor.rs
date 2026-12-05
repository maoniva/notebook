use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer};
use geometry::{Rect, Scale};
use skia_safe::{AlphaType, Canvas, Color, ColorType, ImageInfo, Paint};

use crate::Image;

/// Draws display lists onto images on the processor, on the calling thread, with Skia's processor target.
///
/// Behind [`FrameRenderer`], it draws onto the image's own pixels, at the image's size.
#[derive(Debug, Default)]
pub struct ProcessorRenderer;

/// Why Skia's processor target could not draw onto an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageNotDrawable;

impl std::fmt::Display for ImageNotDrawable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Skia's processor target cannot draw onto an image of this size")
    }
}

impl std::error::Error for ImageNotDrawable {}

impl ProcessorRenderer {
    /// A renderer on the processor.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl FrameRenderer for ProcessorRenderer {
    type Target = Image;
    type NotDrawn = ImageNotDrawable;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut Image,
    ) -> Result<(), ImageNotDrawable> {
        let size = target.size();
        let info = ImageInfo::new(
            (i32::from(size.width), i32::from(size.height)),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let canvas = Canvas::from_raster_direct(&info, target.premultiplied_rgba_mut(), None, None)
            .ok_or(ImageNotDrawable)?;
        canvas.clear(Color::TRANSPARENT);
        canvas.scale((scale.0, scale.0));
        draw_items(&canvas, display_list);
        Ok(())
    }
}

fn draw_items(canvas: &Canvas, display_list: &DisplayList) {
    for item in display_list.items() {
        if let DisplayItem::FillRect { rect, colour } = item {
            canvas.draw_rect(skia_rect(*rect), &fill_paint(*colour));
        }
    }
}

fn skia_rect(rect: Rect) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

fn fill_paint(colour: Colour) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(Color::from_argb(
        colour.alpha,
        colour.red,
        colour.green,
        colour.blue,
    ));
    paint.set_anti_alias(true);
    paint
}
