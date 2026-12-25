use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;
use skia_safe::{Canvas, Color};

use crate::frame_drawing::FrameDrawing;
use crate::{FrameLayers, Image, LayerGroupDrawing};

/// Draws display lists onto images on the processor, on the calling thread, with Skia's processor target.
///
/// Behind [`FrameRenderer`], it draws onto the image's own pixels, at the image's size.
#[derive(Debug, Default)]
pub struct ProcessorRenderer {
    frame_drawing: FrameDrawing,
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

    /// Draws the frames from now on straight through or from kept images. Until it is called they are drawn straight
    /// through. What is kept stays kept either way.
    pub const fn set_layer_group_drawing(&mut self, layer_group_drawing: LayerGroupDrawing) {
        self.frame_drawing
            .set_layer_group_drawing(layer_group_drawing);
    }

    /// The frame layers kept, for a reader of what a frame drew again.
    #[must_use]
    pub const fn frame_layers(&self) -> &FrameLayers {
        self.frame_drawing.frame_layers()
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
        let info = target.size().skia_info_of_premultiplied_rgba();
        let canvas = Canvas::from_raster_direct(&info, target.premultiplied_rgba_mut(), None, None)
            .ok_or(ImageNotDrawable)?;
        canvas.clear(Color::TRANSPARENT);
        self.frame_drawing.draw(&canvas, display_list, scale);
        Ok(())
    }
}
