use drawing::{DisplayList, FrameRenderer, GlyphRun};
use geometry::Scale;
use vello_cpu::kurbo::{self, Affine};
use vello_cpu::peniko;
use vello_cpu::{RenderContext, RenderSettings, Resources};

use crate::display_list_drawing::{PreparedFonts, VelloCanvas, draw_display_list, vello_glyphs};
use crate::{Image, ImageSize};

/// Draws display lists into images on the processor, keeping what it prepared for each font between drawings.
///
/// Behind [`FrameRenderer`], it draws onto the image's own pixels, at the image's size.
pub struct ProcessorRenderer {
    worker_threads: u16,
    resources: Resources,
    fonts: PreparedFonts,
}

impl std::fmt::Debug for ProcessorRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessorRenderer")
            .field("worker_threads", &self.worker_threads)
            .field("font_count", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

impl ProcessorRenderer {
    /// A renderer that draws on `worker_threads` threads besides the calling one, or on the calling thread alone
    /// when it is 0.
    #[must_use]
    pub fn new(worker_threads: u16) -> Self {
        Self {
            worker_threads,
            resources: Resources::new(),
            fonts: PreparedFonts::default(),
        }
    }

    /// Draws a display list into a new image `width` by `height` pixels, which starts clear, at one image pixel per
    /// pixel of the display list.
    pub fn draw(&mut self, display_list: &DisplayList, width: u16, height: u16) -> Image {
        self.draw_at_scale(display_list, Scale(1.0), ImageSize { width, height })
    }

    /// Draws a display list into a new image of `size`, which starts clear, at `scale` image pixels per pixel of
    /// the display list.
    pub fn draw_at_scale(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: ImageSize,
    ) -> Image {
        let mut image = Image::blank(size);
        self.draw_onto(display_list, scale, &mut image);
        image
    }

    fn draw_onto(&mut self, display_list: &DisplayList, scale: Scale, image: &mut Image) {
        let settings = RenderSettings {
            num_threads: self.worker_threads,
            ..RenderSettings::default()
        };
        let mut canvas = ProcessorCanvas {
            context: RenderContext::new_with(image.width(), image.height(), settings),
            resources: &mut self.resources,
        };
        let skipped_glyph_count =
            draw_display_list(&mut canvas, &mut self.fonts, display_list, scale);
        canvas.context.flush();
        canvas.context.render(image.pixmap_mut(), canvas.resources);
        image.set_skipped_glyph_count(skipped_glyph_count);
    }
}

impl FrameRenderer for ProcessorRenderer {
    type Target = Image;
    type NotDrawn = std::convert::Infallible;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut Image,
    ) -> Result<(), Self::NotDrawn> {
        target.pixmap_mut().data_as_u8_slice_mut().fill(0);
        self.draw_onto(display_list, scale, target);
        Ok(())
    }
}

struct ProcessorCanvas<'a> {
    context: RenderContext,
    resources: &'a mut Resources,
}

impl VelloCanvas for ProcessorCanvas<'_> {
    fn set_transform(&mut self, transform: Affine) {
        self.context.set_transform(transform);
    }

    fn set_paint(&mut self, colour: peniko::Color) {
        self.context.set_paint(colour);
    }

    fn fill_rect(&mut self, rect: &kurbo::Rect) {
        self.context.fill_rect(rect);
    }

    fn fill_path(&mut self, path: &kurbo::BezPath) {
        self.context.fill_path(path);
    }

    fn fill_glyphs(&mut self, font: &peniko::FontData, glyph_run: &GlyphRun) -> usize {
        self.context
            .glyph_run(self.resources, font)
            .font_size(glyph_run.font_size)
            .normalized_coords(&glyph_run.normalized_coords)
            .hint(true)
            .fill_glyphs(vello_glyphs(glyph_run))
            .map_or_else(|error| error.skipped_count, |()| 0)
    }
}
