use drawing::{Colour, DisplayList, FrameSize};
use geometry::Scale;
use skia_safe::gpu::{self, Budgeted, SurfaceOrigin};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo};

use super::renderer::{GraphicsCardRenderer, NotDrawn};
use super::texture::MetalTexture;
use crate::display_list_drawing::draw_display_list;

/// A display list Skia drew once onto an image it keeps on the graphics card, to draw again at any place without
/// drawing the list, as a frame layer would be.
pub struct KeptImage {
    image: skia_safe::Image,
}

impl std::fmt::Debug for KeptImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptImage")
            .field("width", &self.image.width())
            .field("height", &self.image.height())
            .finish()
    }
}

/// A kept image and where its left edge lies, in device pixels.
#[derive(Clone, Copy, Debug)]
pub struct PlacedImage<'a> {
    /// The image.
    pub image: &'a KeptImage,
    /// Where its left edge lies.
    pub left: f32,
}

impl GraphicsCardRenderer {
    /// Draws `display_list` at `scale` onto a new image of `size` device pixels kept on the graphics card, or gives
    /// none when Skia makes no surface for it.
    pub fn keep_image(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Option<KeptImage> {
        let info = ImageInfo::new(
            (i32::from(size.width.max(1)), i32::from(size.height.max(1))),
            ColorType::BGRA8888,
            AlphaType::Premul,
            None,
        );
        let mut surface = gpu::surfaces::render_target(
            self.context_mut(),
            Budgeted::Yes,
            &info,
            None,
            SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        let (context, typefaces) = self.context_and_typefaces();
        draw_display_list(canvas, typefaces, display_list, scale);
        let image = surface.image_snapshot();
        context.flush_and_submit().ok()?;
        Some(KeptImage { image })
    }

    /// Fills `target` with `background` and draws each kept image over it with its left edge at its place, in
    /// device pixels, and hands the commands to the command queue.
    ///
    /// # Errors
    ///
    /// Returns [`NotDrawn`] when Skia cannot draw onto the texture or hand its commands on.
    pub fn draw_kept_images(
        &mut self,
        placed: &[PlacedImage<'_>],
        background: Colour,
        target: &MetalTexture,
    ) -> Result<(), NotDrawn> {
        let mut surface = self.wrapped(target)?;
        let canvas = surface.canvas();
        canvas.clear(Color::from_argb(
            background.alpha,
            background.red,
            background.green,
            background.blue,
        ));
        for placed in placed {
            canvas.draw_image(&placed.image.image, (placed.left, 0.0), None);
        }
        if self
            .context_mut()
            .flush_and_submit_surface(&mut surface, None)
            .is_err()
        {
            return Err(NotDrawn::NotSubmitted);
        }
        Ok(())
    }
}
