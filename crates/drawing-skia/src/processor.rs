use drawing::{DisplayList, FrameRenderer, KeptImagesToLetGo};
use geometry::{Scale, Size, whole_pixels_covering, whole_pixels_u16};
use skia_safe::{Canvas, Color};

use crate::frame_drawing::FrameDrawing;
use crate::{BandLength, FrameLayers, Image, ImageSize, LayerGroupDrawing, MemoryLimit};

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

    /// Holds the kept images to `memory_limit` from the next frame on, in place of the four screens a renderer starts
    /// with.
    pub const fn set_memory_limit(&mut self, memory_limit: MemoryLimit) {
        self.frame_drawing.set_memory_limit(memory_limit);
    }

    /// Keeps each layer larger than the frame that is drawn from now on as bands of `band_length`, in place of the 256
    /// points a renderer starts with. A layer kept already keeps the bands it has.
    pub const fn set_band_length(&mut self, band_length: BandLength) {
        self.frame_drawing.set_band_length(band_length);
    }

    /// Draws `display_list` at `scale` into a new image, as many image pixels wide and tall as cover `size` at that
    /// scale.
    ///
    /// # Panics
    ///
    /// When Skia cannot draw onto an image of that size, unless the image holds no pixels.
    pub fn draw_new_image(
        &mut self,
        display_list: &DisplayList,
        size: Size,
        scale: Scale,
    ) -> Image {
        let mut image = Image::blank(ImageSize {
            width: whole_pixels_u16(whole_pixels_covering(size.width * scale.0)),
            height: whole_pixels_u16(whole_pixels_covering(size.height * scale.0)),
        });
        if let Err(not_drawable) = self.draw_frame(display_list, scale, &mut image) {
            assert!(
                image.premultiplied_rgba().is_empty(),
                "an image of {} by {} pixels must be drawable: {not_drawable}",
                image.width(),
                image.height()
            );
        }
        image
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

    fn start_frame_in_stretches(&mut self, stretches: usize) {
        self.frame_drawing.start_frame_in_stretches(stretches);
    }

    fn let_go_of_kept_images(&mut self, which: KeptImagesToLetGo) {
        self.frame_drawing.let_go_of_kept_images(which);
    }
}
