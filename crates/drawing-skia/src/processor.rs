use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;
use skia_safe::{AlphaType, Canvas, Color, ColorType, ImageInfo};

use crate::Image;
use crate::display_list_drawing::draw_display_list;
use crate::typefaces::Typefaces;

/// Draws display lists onto images on the processor, on the calling thread, with Skia's processor target.
///
/// Behind [`FrameRenderer`], it draws onto the image's own pixels, at the image's size.
#[derive(Debug, Default)]
pub struct ProcessorRenderer {
    typefaces: Typefaces,
}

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
    /// A renderer on the processor, which has made no typeface yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
        let skipped_glyph_count =
            draw_display_list(&canvas, &mut self.typefaces, display_list, scale);
        drop(canvas);
        target.set_skipped_glyph_count(skipped_glyph_count);
        Ok(())
    }
}
