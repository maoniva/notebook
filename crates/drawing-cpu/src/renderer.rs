use drawing::{Colour, DisplayItem, DisplayList, FontData, FrameRenderer, GlyphRun};
use geometry::{Rect, Scale};
use vello_cpu::kurbo::{self, Affine, Shape as _};
use vello_cpu::peniko::{self, Blob};
use vello_cpu::{RenderContext, RenderSettings, Resources};

use crate::{Image, ImageSize};

/// Draws display lists into images, keeping what it prepared for each font between drawings.
pub struct Renderer {
    worker_threads: u16,
    resources: Resources,
    prepared_fonts: Vec<(FontData, peniko::FontData)>,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer")
            .field("worker_threads", &self.worker_threads)
            .field("font_count", &self.prepared_fonts.len())
            .finish_non_exhaustive()
    }
}

impl Renderer {
    /// A renderer that draws on `worker_threads` threads besides the calling one, or on the calling thread alone
    /// when it is 0.
    #[must_use]
    pub fn new(worker_threads: u16) -> Self {
        Self {
            worker_threads,
            resources: Resources::new(),
            prepared_fonts: Vec::new(),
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
        let (width, height) = (image.width(), image.height());
        let scaling = Affine::scale(f64::from(scale.0));
        let settings = RenderSettings {
            num_threads: self.worker_threads,
            ..RenderSettings::default()
        };
        let mut context = RenderContext::new_with(width, height, settings);
        let mut skipped_glyph_count = 0;
        for item in display_list.items() {
            match item {
                DisplayItem::FillRect { rect, colour } => {
                    fill_rect(&mut context, scaling, *rect, *colour);
                }
                DisplayItem::FillRoundedRect {
                    rect,
                    corner_radius,
                    colour,
                } => {
                    let rounded = kurbo::RoundedRect::new(
                        f64::from(rect.origin.x),
                        f64::from(rect.origin.y),
                        f64::from(rect.origin.x + rect.size.width),
                        f64::from(rect.origin.y + rect.size.height),
                        f64::from(*corner_radius),
                    );
                    fill_rounded_rect(&mut context, scaling, rounded, *colour);
                }
                DisplayItem::GlyphRun(glyph_run) => {
                    skipped_glyph_count += self.fill_glyph_run(&mut context, scaling, glyph_run);
                }
            }
        }
        context.flush();
        context.render(image.pixmap_mut(), &mut self.resources);
        image.set_skipped_glyph_count(skipped_glyph_count);
    }

    fn fill_glyph_run(
        &mut self,
        context: &mut RenderContext,
        scaling: Affine,
        glyph_run: &GlyphRun,
    ) -> usize {
        let font = self.renderer_font(&glyph_run.font);
        context.set_transform(
            scaling
                * Affine::translate((f64::from(glyph_run.origin.x), f64::from(glyph_run.origin.y))),
        );
        context.set_paint(paint_of(glyph_run.colour));
        let glyphs = glyph_run.glyphs.iter().map(|glyph| vello_cpu::Glyph {
            id: glyph.id,
            x: glyph.place.x,
            y: glyph.place.y,
        });
        let outcome = context
            .glyph_run(&mut self.resources, &font)
            .font_size(glyph_run.font_size)
            .normalized_coords(&glyph_run.normalized_coords)
            .hint(true)
            .fill_glyphs(glyphs);
        context.reset_transform();
        outcome.map_or_else(|error| error.skipped_count, |()| 0)
    }

    fn renderer_font(&mut self, font: &FontData) -> peniko::FontData {
        if let Some((_, renderer_font)) =
            self.prepared_fonts.iter().find(|(known, _)| known == font)
        {
            return renderer_font.clone();
        }
        let renderer_font = peniko::FontData::new(
            Blob::new(std::sync::Arc::clone(font.shared_bytes())),
            font.index(),
        );
        self.prepared_fonts
            .push((font.clone(), renderer_font.clone()));
        renderer_font
    }
}

impl FrameRenderer for Renderer {
    type Target = Image;
    type NotDrawn = std::convert::Infallible;

    /// Draws onto the image's own pixels, at its size, on the processor.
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

fn fill_rect(context: &mut RenderContext, scaling: Affine, rect: Rect, colour: Colour) {
    context.set_transform(scaling);
    context.set_paint(paint_of(colour));
    context.fill_rect(&kurbo::Rect::new(
        f64::from(rect.origin.x),
        f64::from(rect.origin.y),
        f64::from(rect.origin.x + rect.size.width),
        f64::from(rect.origin.y + rect.size.height),
    ));
    context.reset_transform();
}

fn fill_rounded_rect(
    context: &mut RenderContext,
    scaling: Affine,
    rounded: kurbo::RoundedRect,
    colour: Colour,
) {
    context.set_transform(scaling);
    context.set_paint(paint_of(colour));
    context.fill_path(&rounded.to_path(ROUNDED_CORNER_TOLERANCE));
    context.reset_transform();
}

const ROUNDED_CORNER_TOLERANCE: f64 = 0.01;

const fn paint_of(colour: Colour) -> peniko::Color {
    peniko::Color::from_rgba8(colour.red, colour.green, colour.blue, colour.alpha)
}
