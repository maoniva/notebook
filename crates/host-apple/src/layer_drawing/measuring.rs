//! What the measuring build draws onto the layer besides the app's frames: kept textures composed by the renderer
//! and by a plain pass, Skia drawing onto the layer's own drawables, and layers of the platform's that are drawn
//! once and then only moved.

use std::time::Instant;

use drawing::{FrameRenderer, FrameSize};
use drawing_vello::measuring::{KeptTexture, PlainComposing};
use drawing_vello::{GraphicsCardSurface, NotPresented};
use host_contract::Frame;
use objc2::rc::Retained;
use objc2_quartz_core::{CAMetalLayer, CATransaction};

use super::{LayerDrawing, presenting_layer, surface_on};

struct MovedLayer {
    #[expect(
        dead_code,
        reason = "the surface is kept so that its layer keeps showing the frame drawn onto it"
    )]
    surface: GraphicsCardSurface,
    layer: Retained<CAMetalLayer>,
}

/// Layers of the platform's, each holding one frame drawn once, that [`Self::place`] moves without drawing.
pub struct MovedLayers {
    parts: Vec<MovedLayer>,
}

impl std::fmt::Debug for MovedLayers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MovedLayers")
            .field("layers", &self.parts.len())
            .finish_non_exhaustive()
    }
}

impl MovedLayers {
    /// How many layers there are.
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// Whether there is no layer.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Puts each layer's left edge at its place of `lefts`, in points from the left edge of the view, inside one
    /// transaction with its actions off. Nothing is drawn or presented.
    pub fn place(&self, lefts: &[f64]) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        for (part, left) in self.parts.iter().zip(lefts) {
            let mut frame = part.layer.frame();
            frame.origin.x = *left;
            part.layer.setFrame(frame);
        }
        CATransaction::commit();
    }
}

impl Drop for MovedLayers {
    fn drop(&mut self) {
        for part in &self.parts {
            part.layer.removeFromSuperlayer();
        }
    }
}

impl LayerDrawing {
    /// Draws `frame`'s display list into a new kept texture of `size` device pixels, for measuring.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the renderer refused the display list.
    pub fn keep_texture_of(
        &mut self,
        frame: &Frame,
        size: FrameSize,
    ) -> Result<KeptTexture, NotPresented> {
        self.renderer
            .draw_into_kept_texture(&frame.display_list, frame.scale, size)
    }

    fn in_transaction_with_nothing_over<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if let Some(over) = self.over_selection.as_ref() {
            over.layer.setHidden(true);
        }
        let drawn = draw(self);
        CATransaction::commit();
        drawn
    }

    /// Composes `placed`, each a kept texture with how far right its left edge goes in device pixels, onto the layer
    /// at `size` device pixels and presents it with the commit that follows, with the layer over the selection
    /// hidden, for measuring.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the layer.
    pub fn compose_kept_textures(
        &mut self,
        placed: &[(&KeptTexture, f64)],
        size: FrameSize,
    ) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        self.in_transaction_with_nothing_over(|this| {
            this.renderer
                .compose_kept_textures(placed, &mut this.surface)
        })
    }

    /// The pipeline [`Self::compose_kept_textures_plainly`] draws with.
    pub fn plain_composing(&self) -> PlainComposing {
        self.renderer.plain_composing()
    }

    /// Composes `placed` as [`Self::compose_kept_textures`] does, with `composing`'s one render pass of textured
    /// rectangles in place of the renderer's scene.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the layer.
    pub fn compose_kept_textures_plainly(
        &mut self,
        composing: &mut PlainComposing,
        placed: &[(&KeptTexture, f64)],
        size: FrameSize,
    ) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        self.in_transaction_with_nothing_over(|this| {
            this.renderer
                .compose_kept_textures_plainly(composing, placed, &mut this.surface)
        })
    }

    /// Makes one layer of the platform's for each of `frames`, over the layer the app's frames are drawn onto and
    /// as large, and draws the frame onto it once at `size` device pixels, presenting each with the commit that
    /// follows.
    ///
    /// # Errors
    ///
    /// Says why when the layer is in no view, or the graphics card cannot draw onto a new layer.
    pub fn layers_drawn_once(
        &mut self,
        frames: &[Frame],
        size: FrameSize,
    ) -> Result<MovedLayers, String> {
        let parent = self.layer.superlayer().ok_or("the layer is in no view")?;
        let place = self.layer.frame();
        let mut layers = MovedLayers { parts: Vec::new() };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let mut drawn = Ok(());
        for frame in frames {
            let layer = presenting_layer();
            layer.setOpaque(true);
            layer.setFrame(place);
            layer.setContentsScale(f64::from(frame.scale.0));
            parent.addSublayer(&layer);
            // SAFETY: the layer is kept beside the surface in `MovedLayer`, declared after it and so dropped after
            // it; the surface is used only here, on the main thread.
            let surface = unsafe { surface_on(&self.renderer, &layer) };
            let mut surface = match surface {
                Ok(surface) => surface,
                Err(unavailable) => {
                    layer.removeFromSuperlayer();
                    drawn = Err(unavailable.to_string());
                    break;
                }
            };
            surface.set_size(size);
            let presented =
                self.renderer
                    .draw_frame(&frame.display_list, frame.scale, &mut surface);
            layers.parts.push(MovedLayer { surface, layer });
            if let Err(not_presented) = presented {
                drawn = Err(not_presented.reason());
                break;
            }
        }
        CATransaction::commit();
        drawn.map(|()| layers)
    }
}

#[cfg(feature = "measuring-metal")]
mod skia {
    use std::ptr::NonNull;

    use drawing_vello::measuring::skia_metal::{MetalDrawable, SkiaDraw, SkiaOnMetal};
    use objc2_quartz_core::CAMetalDrawable;

    use super::{FrameSize, Instant, LayerDrawing};

    impl LayerDrawing {
        /// Skia's context on the Metal device and queue the renderer draws with.
        ///
        /// # Errors
        ///
        /// Says why when Skia made none.
        pub fn skia(&self) -> Result<SkiaOnMetal, String> {
            SkiaOnMetal::new(&self.renderer)
        }

        /// Draws `draw` with Skia onto the layer's next drawable, of `size` device pixels, and presents it with the
        /// commit that follows, with the layer over the selection hidden. The layer's textures are let be read as
        /// well as drawn onto from here on, as Skia's own example sets a layer up, until [`Self::end_skia`].
        ///
        /// # Errors
        ///
        /// Says why when the layer gave no drawable of that size or Skia could not draw onto it.
        pub fn draw_with_skia(
            &mut self,
            skia: &mut SkiaOnMetal,
            draw: SkiaDraw<'_>,
            size: FrameSize,
        ) -> Result<(), String> {
            self.in_transaction_with_nothing_over(|this| {
                if this.layer.framebufferOnly() {
                    this.layer.setFramebufferOnly(false);
                }
                let pixels = this.layer.drawableSize();
                if (pixels.width, pixels.height) != (f64::from(size.width), f64::from(size.height))
                {
                    return Err(format!(
                        "the layer's drawables are {} by {}, not {} by {}",
                        pixels.width, pixels.height, size.width, size.height
                    ));
                }
                let started = Instant::now();
                let drawable = this
                    .layer
                    .nextDrawable()
                    .ok_or("the layer gave no drawable")?;
                let waited_for = started.elapsed();
                let texture = drawable.texture();
                let target = MetalDrawable {
                    drawable: NonNull::from(&*drawable).cast(),
                    texture: NonNull::from(&*texture).cast(),
                    size,
                    waited_for,
                };
                // SAFETY: the drawable and its texture are alive until the end of this closure, the texture is the
                // drawable's own, of the layer's drawable size, which was just compared with `size`, in the
                // layer's format, BGRA8Unorm, and a layer is used on the main thread.
                unsafe { skia.draw_and_present(target, draw) }
            })
        }

        /// Sets the layer's textures back to be drawn onto only, as the renderer set them up.
        pub fn end_skia(&self) {
            self.layer.setFramebufferOnly(true);
        }
    }
}
