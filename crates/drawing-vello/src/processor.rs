use std::sync::Arc;

use drawing::{DisplayList, FrameRenderer, GlyphRun};
use geometry::Scale;
use vello_cpu::kurbo::{self, Affine};
use vello_cpu::peniko;
use vello_cpu::{RenderContext, Resources};

use crate::display_list_drawing::{
    BlurredRoundedRect, PictureKey, PreparedFont, PreparedFonts, VelloCanvas, draw_display_list,
    picture_paint, vello_glyphs,
};
use crate::{Image, ImageSize};

/// Draws display lists into images on the processor, on the calling thread, keeping what it prepared for each font
/// between drawings.
///
/// Behind [`FrameRenderer`], it draws onto the image's own pixels, at the image's size.
#[derive(Default)]
pub struct ProcessorRenderer {
    resources: Resources,
    fonts: PreparedFonts,
}

impl std::fmt::Debug for ProcessorRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessorRenderer")
            .field("font_count", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

impl ProcessorRenderer {
    /// A renderer that has prepared no font yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws a display list into a new image `width` by `height` pixels, which starts clear, at one image pixel per
    /// pixel of the display list.
    pub fn draw(&mut self, display_list: &DisplayList, width: u16, height: u16) -> Image {
        let mut image = Image::blank(ImageSize { width, height });
        self.draw_onto(display_list, Scale(1.0), &mut image);
        image
    }

    fn draw_onto(&mut self, display_list: &DisplayList, scale: Scale, image: &mut Image) {
        let mut canvas = ProcessorCanvas {
            context: RenderContext::new(image.width(), image.height()),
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

    fn set_gradient(&mut self, gradient: peniko::Gradient) {
        self.context.set_paint(gradient);
    }

    fn fill_rect(&mut self, rect: &kurbo::Rect) {
        self.context.fill_rect(rect);
    }

    fn fill_path(&mut self, path: &kurbo::BezPath) {
        self.context.fill_path(path);
    }

    fn fill_path_with_blurred_rounded_rect(
        &mut self,
        path: &kurbo::BezPath,
        blurred: &BlurredRoundedRect,
    ) {
        self.context.set_fill_rule(peniko::Fill::EvenOdd);
        self.context.fill_blurred_rounded_rect_in(
            path,
            &blurred.rect,
            blurred.corner_radius,
            blurred.vello_blur_deviation,
            false,
        );
        self.context.set_fill_rule(peniko::Fill::NonZero);
    }

    fn stroke_path(&mut self, path: &kurbo::BezPath, width: f64) {
        self.context.set_stroke(
            kurbo::Stroke::new(width)
                .with_caps(kurbo::Cap::Round)
                .with_join(kurbo::Join::Round),
        );
        self.context.stroke_path(path);
    }

    fn push_clip(&mut self, path: &kurbo::BezPath) {
        self.context.push_clip_layer(path);
    }

    fn pop_clip(&mut self) {
        self.context.pop_layer();
    }

    fn push_opacity(&mut self, opacity: f32) {
        self.context.push_opacity_layer(opacity);
    }

    fn pop_opacity(&mut self) {
        self.context.pop_layer();
    }

    fn fill_picture(
        &mut self,
        _key: PictureKey,
        picture: &Arc<vello_cpu::Pixmap>,
        transform: Affine,
    ) {
        self.context.set_transform(transform);
        self.context
            .set_paint(picture_paint(vello_cpu::ImageSource::Pixmap(Arc::clone(
                picture,
            ))));
        self.context.fill_rect(&kurbo::Rect::new(
            0.0,
            0.0,
            f64::from(picture.width()),
            f64::from(picture.height()),
        ));
    }

    fn fill_glyphs(&mut self, font: &PreparedFont, glyph_run: &GlyphRun) -> usize {
        self.context
            .glyph_run(self.resources, &font.vello_font)
            .atlas_cache(font.has_picture_glyphs)
            .font_size(glyph_run.font_size)
            .normalized_coords(&glyph_run.normalized_coords)
            .hint(true)
            .fill_glyphs(vello_glyphs(glyph_run))
            .map_or_else(|error| error.skipped_count, |()| 0)
    }
}
