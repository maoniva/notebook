//! Skia's Ganesh engine drawing with Metal onto a drawable of the layer the renderer draws onto, for the measuring
//! build's Skia test mode. Skia is given the graphics library's own Metal device and queue, so the layer needs no
//! change of device, and the drawable is presented as the graphics library presents one with the transaction.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLCommandBuffer, MTLCommandQueue, MTLDrawable};
use skia_safe::gpu::{self, mtl};
use skia_safe::{AlphaType, Color, ColorType, Image, ImageInfo, Surface};

use super::metal::{marker_buffer, metal_device, metal_queue};
use super::skia::{SkiaDrawn, SkiaFonts, draw_display_list};
use super::{DrawnParts, note_drawn_parts, note_presented, waits_for_graphics_card};
use crate::graphics_card::GraphicsCardRenderer;

/// What Skia draws onto a drawable.
#[derive(Clone, Copy, Debug)]
pub enum SkiaDraw<'a> {
    /// A display list at a scale, whole.
    DisplayList(&'a DisplayList, Scale),
    /// The kept images side by side: each with how far right of the left edge its own left edge goes, in device
    /// pixels.
    KeptImages(&'a [f64]),
}

/// A drawable of a `CAMetalLayer` for Skia to draw onto and present.
#[derive(Clone, Copy, Debug)]
pub struct MetalDrawable {
    /// The drawable, an `id<CAMetalDrawable>`.
    pub drawable: NonNull<c_void>,
    /// Its texture, an `id<MTLTexture>`.
    pub texture: NonNull<c_void>,
    /// The texture's size in device pixels.
    pub size: FrameSize,
    /// How long the layer took to give the drawable.
    pub waited_for: Duration,
}

/// Skia's Ganesh context on the renderer's Metal device and queue, with the fonts and images it keeps.
pub struct SkiaOnMetal {
    context: gpu::DirectContext,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    fonts: SkiaFonts,
    kept: Vec<(Surface, Image)>,
    last_drawn: SkiaDrawn,
}

impl std::fmt::Debug for SkiaOnMetal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkiaOnMetal")
            .field("kept", &self.kept.len())
            .finish_non_exhaustive()
    }
}

fn image_info(size: FrameSize) -> ImageInfo {
    ImageInfo::new(
        (i32::from(size.width.max(1)), i32::from(size.height.max(1))),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    )
}

impl SkiaOnMetal {
    /// Makes Skia's context on the Metal device and queue `renderer` draws with.
    ///
    /// # Errors
    ///
    /// Says why when the renderer does not draw with Metal or Skia makes no context.
    pub fn new(renderer: &GraphicsCardRenderer) -> Result<Self, String> {
        let device = metal_device(&renderer.device).ok_or("the renderer has no Metal device")?;
        let queue = metal_queue(&renderer.queue).ok_or("the renderer has no Metal queue")?;
        // SAFETY: both pointers are to live Metal objects, a device and a command queue of that device, which Skia
        // retains for as long as its context lives.
        let backend = unsafe {
            mtl::BackendContext::new(
                Retained::as_ptr(&device).cast::<c_void>(),
                Retained::as_ptr(&queue).cast::<c_void>(),
            )
        };
        let context = gpu::direct_contexts::make_metal(&backend, None)
            .ok_or("Skia made no context on the Metal device")?;
        Ok(Self {
            context,
            queue,
            fonts: SkiaFonts::default(),
            kept: Vec::new(),
            last_drawn: SkiaDrawn::default(),
        })
    }

    /// How much of the last display list was drawn.
    #[must_use]
    pub const fn last_drawn(&self) -> SkiaDrawn {
        self.last_drawn
    }

    /// How many images are kept.
    #[must_use]
    pub fn kept_image_count(&self) -> usize {
        self.kept.len()
    }

    /// Draws `list` at `scale` into a new image of `size` device pixels on the graphics card and keeps it after
    /// those kept before, waiting for the graphics card to finish.
    ///
    /// # Errors
    ///
    /// Says why when Skia made no surface.
    pub fn keep_image_of(
        &mut self,
        list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Result<(), String> {
        let mut surface = gpu::surfaces::render_target(
            &mut self.context,
            gpu::Budgeted::No,
            &image_info(size),
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
        .ok_or("Skia made no surface on the graphics card to keep an image in")?;
        surface.canvas().clear(Color::WHITE);
        self.last_drawn = draw_display_list(surface.canvas(), &mut self.fonts, list, scale);
        let image = surface.image_snapshot();
        let _ = self.context.flush_submit_and_sync_cpu();
        self.kept.push((surface, image));
        Ok(())
    }

    /// Lets go of every kept image.
    pub fn drop_kept_images(&mut self) {
        self.kept.clear();
        self.context.free_gpu_resources();
    }

    /// Draws `draw` onto `target`'s texture and presents the drawable as a layer that presents with the
    /// transaction wants: once its commands are scheduled, or finished when
    /// [`wait_for_graphics_card`](super::wait_for_graphics_card) asked for the wait. The parts' times are given by
    /// [`take_drawn_parts`](super::take_drawn_parts).
    ///
    /// # Safety
    ///
    /// `target.drawable` must point to a live `CAMetalDrawable`, `target.texture` to its texture, of `target.size`
    /// device pixels in the format BGRA8Unorm, and the call must be on the main thread.
    ///
    /// # Errors
    ///
    /// Says why when Skia could not draw onto the texture; the drawable is then not presented.
    pub unsafe fn draw_and_present(
        &mut self,
        target: MetalDrawable,
        draw: SkiaDraw<'_>,
    ) -> Result<(), String> {
        let mut parts = DrawnParts {
            next_texture: target.waited_for,
            ..DrawnParts::default()
        };
        let mut last = Instant::now();
        let mut lap = || {
            let now = Instant::now();
            let lap = now.duration_since(last);
            last = now;
            lap
        };
        // SAFETY: the caller promises the texture is a live Metal texture, which Skia retains while it is wrapped.
        let texture = unsafe { mtl::TextureInfo::new(target.texture.as_ptr().cast_const()) };
        let size = (
            i32::from(target.size.width.max(1)),
            i32::from(target.size.height.max(1)),
        );
        let render_target = gpu::backend_render_targets::make_mtl(size, &texture);
        let mut surface = gpu::surfaces::wrap_backend_render_target(
            &mut self.context,
            &render_target,
            gpu::SurfaceOrigin::TopLeft,
            ColorType::BGRA8888,
            None,
            None,
        )
        .ok_or("Skia could not draw onto the layer's texture")?;
        let canvas = surface.canvas();
        canvas.clear(Color::WHITE);
        match draw {
            SkiaDraw::DisplayList(list, scale) => {
                self.last_drawn = draw_display_list(canvas, &mut self.fonts, list, scale);
            }
            SkiaDraw::KeptImages(lefts) => {
                for ((_, image), left) in self.kept.iter().zip(lefts) {
                    #[expect(
                        clippy::cast_possible_truncation,
                        reason = "a place on the screen fits a float"
                    )]
                    let left = *left as f32;
                    canvas.draw_image(image, (left, 0.0), None);
                }
            }
        }
        parts.scene = lap();
        let _ = self.context.flush_and_submit_surface(&mut surface, None);
        drop(surface);
        parts.render = lap();
        let (buffer, marker) =
            marker_buffer(&self.queue).ok_or("Metal gave no command buffer to present with")?;
        parts.marker = Some(marker);
        buffer.commit();
        if waits_for_graphics_card() {
            parts.submit_and_present = lap();
            buffer.waitUntilCompleted();
            parts.waited_for_graphics_card = Some(lap());
        } else {
            buffer.waitUntilScheduled();
        }
        // SAFETY: the caller promises the pointer is to a live drawable, used here on the main thread.
        let drawable: &ProtocolObject<dyn MTLDrawable> = unsafe { target.drawable.cast().as_ref() };
        let presented = block2::RcBlock::new(
            move |drawable: NonNull<ProtocolObject<dyn MTLDrawable>>| {
                // SAFETY: Metal passes the live drawable that was presented.
                let presented_s = unsafe { drawable.as_ref() }.presentedTime();
                note_presented(marker, presented_s * 1000.0);
            },
        );
        // SAFETY: every object answers `respondsToSelector:`, and the simulator's drawables have no such handler.
        let tells_when_presented: bool = unsafe {
            objc2::msg_send![drawable, respondsToSelector: objc2::sel!(addPresentedHandler:)]
        };
        if tells_when_presented {
            // SAFETY: Metal copies the block and calls it once, on a thread of its own; it captures plain data.
            unsafe { drawable.addPresentedHandler(block2::RcBlock::as_ptr(&presented)) };
        }
        drawable.present();
        parts.submit_and_present += lap();
        note_drawn_parts(parts);
        Ok(())
    }
}
