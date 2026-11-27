//! Measuring, built only with the feature `measuring`: how long each part of drawing a frame takes, with the wait
//! for the graphics card to finish it when asked for, and throwaway drawing that keeps a frame as a texture and
//! composes kept textures onto a surface, to learn whether composing fits a refresh.
//!
//! Metal's own times for a frame, `GPUStartTime` and `GPUEndTime`, are not read: the graphics library gives no
//! Metal command buffer of a frame it encoded. With the feature `measuring-metal`, each drawing commits an empty
//! command buffer of its own, a [`Marker`], on the same Metal queue straight after the frame's commands, and the
//! time until Metal calls its completed handler is how long the graphics card took to finish the frame, queueing
//! included, with nothing on the main thread waiting for it.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use vello_cpu::kurbo::{self, Affine};
use vello_cpu::peniko;

use super::{
    GraphicsCardCanvas, GraphicsCardRenderer, GraphicsCardSurface, NotPresented, PictureUploads,
    SURFACE_FORMAT,
};
use crate::display_list_drawing::draw_display_list;

#[cfg(feature = "measuring-metal")]
mod metal;
mod plain_composing;
#[cfg(feature = "measuring-skia")]
pub mod skia;
#[cfg(feature = "measuring-metal")]
pub mod skia_metal;

pub use plain_composing::PlainComposing;

/// The name of one frame's commands on the graphics card, whose finishing [`take_finished_markers`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Marker(pub u64);

static NEXT_MARKER: AtomicU64 = AtomicU64::new(1);
static FINISHED_MARKERS: Mutex<Vec<(Marker, Duration)>> = Mutex::new(Vec::new());

/// A marker no drawing has yet.
#[must_use]
pub fn new_marker() -> Marker {
    Marker(NEXT_MARKER.fetch_add(1, Ordering::Relaxed))
}

/// Notes, from any thread, that the graphics card finished the commands of `marker`, `after` they were submitted.
pub fn finish_marker(marker: Marker, after: Duration) {
    if let Ok(mut finished) = FINISHED_MARKERS.lock() {
        finished.push((marker, after));
    }
}

/// Every marker finished since the last call, with how long after its commands were submitted.
#[must_use]
pub fn take_finished_markers() -> Vec<(Marker, Duration)> {
    FINISHED_MARKERS
        .lock()
        .map(|mut finished| std::mem::take(&mut *finished))
        .unwrap_or_default()
}

static PRESENTED_MARKERS: Mutex<Vec<(Marker, f64)>> = Mutex::new(Vec::new());

/// Notes, from any thread, that the drawable of `marker`'s frame reached the screen at `presented_ms`, on the clock
/// of the display link; 0 when it never did.
pub fn note_presented(marker: Marker, presented_ms: f64) {
    if let Ok(mut presented) = PRESENTED_MARKERS.lock() {
        presented.push((marker, presented_ms));
    }
}

/// Every marker whose drawable was presented since the last call, with when, on the clock of the display link.
#[must_use]
pub fn take_presented_markers() -> Vec<(Marker, f64)> {
    PRESENTED_MARKERS
        .lock()
        .map(|mut presented| std::mem::take(&mut *presented))
        .unwrap_or_default()
}

/// How long each part of drawing one display list onto one target took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawnParts {
    /// Waiting for the surface's next texture.
    pub next_texture: Duration,
    /// Building the renderer's scene from the display list, or from the kept textures.
    pub scene: Duration,
    /// The renderer's `render`, which encodes the scene's commands.
    pub render: Duration,
    /// Submitting the commands and presenting the texture.
    pub submit_and_present: Duration,
    /// Waiting for the graphics card to finish, when [`wait_for_graphics_card`] asked for it.
    pub waited_for_graphics_card: Option<Duration>,
    /// The marker committed after the drawing's commands, where the platform has one.
    pub marker: Option<Marker>,
}

thread_local! {
    static DRAWN: RefCell<Vec<DrawnParts>> = const { RefCell::new(Vec::new()) };
    static WAITS: Cell<bool> = const { Cell::new(false) };
}

/// The parts of every drawing since the last call, oldest first.
#[must_use]
pub fn take_drawn_parts() -> Vec<DrawnParts> {
    DRAWN.with_borrow_mut(std::mem::take)
}

/// Adds the parts of a drawing made outside the renderer, such as one a host made with the platform's own layers.
pub fn note_drawn_parts(parts: DrawnParts) {
    DRAWN.with_borrow_mut(|drawn| drawn.push(parts));
}

/// Whether drawings wait for the graphics card, as [`wait_for_graphics_card`] last said.
#[must_use]
pub fn waits_for_graphics_card() -> bool {
    WAITS.get()
}

/// From now on, waits or does not wait for the graphics card to finish each drawing before presenting it, and
/// measures the wait.
pub fn wait_for_graphics_card(waits: bool) {
    WAITS.set(waits);
}

/// The timer of one drawing's parts.
pub(super) struct PartsTimer {
    last: Instant,
    parts: DrawnParts,
}

impl PartsTimer {
    pub(super) fn start() -> Self {
        Self {
            last: Instant::now(),
            parts: DrawnParts::default(),
        }
    }

    fn lap(&mut self) -> Duration {
        let now = Instant::now();
        let lap = now.duration_since(self.last);
        self.last = now;
        lap
    }

    pub(super) fn got_texture(&mut self) {
        self.parts.next_texture = self.lap();
    }

    pub(super) fn built_scene(&mut self) {
        self.parts.scene = self.lap();
    }

    pub(super) fn rendered(&mut self) {
        self.parts.render = self.lap();
    }

    /// Called after the commands are submitted and before the texture is presented.
    pub(super) fn submitted(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        #[cfg(feature = "measuring-metal")]
        {
            self.parts.marker = metal::commit_marker_after(queue);
        }
        #[cfg(not(feature = "measuring-metal"))]
        let _ = queue;
        if WAITS.get() {
            let submit = self.lap();
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            self.parts.waited_for_graphics_card = Some(self.lap());
            self.parts.submit_and_present = submit;
        }
    }

    pub(super) fn presented(mut self) {
        let lap = self.lap();
        self.parts.submit_and_present += lap;
        DRAWN.with_borrow_mut(|drawn| drawn.push(self.parts));
    }
}

/// A frame kept as a texture of the graphics card, which [`GraphicsCardRenderer::compose_kept_textures`] draws again
/// without its display list.
pub struct KeptTexture {
    view: wgpu::TextureView,
    size: FrameSize,
}

impl std::fmt::Debug for KeptTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptTexture")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl KeptTexture {
    /// Its size, in device pixels.
    #[must_use]
    pub const fn size(&self) -> FrameSize {
        self.size
    }
}

impl GraphicsCardRenderer {
    /// Draws `display_list` at `scale` into a new texture of `size` device pixels and keeps it, waiting for the
    /// graphics card to finish.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the renderer refused the display list.
    pub fn draw_into_kept_texture(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Result<KeptTexture, NotPresented> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept texture"),
            size: wgpu::Extent3d {
                width: u32::from(size.width.max(1)),
                height: u32::from(size.height.max(1)),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SURFACE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.scene.reset_and_resize(size.width, size.height);
        let mut texture_bindings = vello_gpu::TextureBindings::new();
        let mut canvas = GraphicsCardCanvas {
            scene: &mut self.scene,
            resources: &mut self.resources,
            transform: Affine::IDENTITY,
            pictures: PictureUploads {
                device: &self.device,
                queue: &self.queue,
                textures: &mut self.picture_textures,
                bindings: &mut texture_bindings,
            },
        };
        let _skipped_glyph_count =
            draw_display_list(&mut canvas, &mut self.fonts, display_list, scale);
        self.renderer
            .render(
                &self.scene,
                &mut self.resources,
                &mut encoder,
                vello_gpu::RenderTarget {
                    view: &view,
                    depth_view: None,
                },
                &texture_bindings,
                vello_gpu::RenderOptions::default(),
            )
            .map_err(|error| NotPresented::Refused(error.to_string()))?;
        self.queue.submit([encoder.finish()]);
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        Ok(KeptTexture { view, size })
    }

    /// Draws each of `placed`, a kept texture with how far right of the target's left edge its own left edge goes in
    /// device pixels, onto `target`'s next texture and presents it. No display list is drawn. The parts' times are
    /// given by [`take_drawn_parts`].
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the surface.
    pub fn compose_kept_textures(
        &mut self,
        placed: &[(&KeptTexture, f64)],
        target: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        let mut timer = PartsTimer::start();
        let texture = target.next_texture()?;
        timer.got_texture();
        let view = texture
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.scene
            .reset_and_resize(target.size().width, target.size().height);
        let mut texture_bindings = vello_gpu::TextureBindings::new();
        for (place, (kept, left)) in placed.iter().enumerate() {
            let id = vello_gpu::TextureId(place as u64);
            texture_bindings.insert(id, kept.view.clone());
            self.scene.set_transform(Affine::translate((*left, 0.0)));
            self.scene.set_paint(vello_cpu::Image {
                image: vello_gpu::ImageSource::external_texture(
                    id,
                    vello_gpu::TextureRegion::Full,
                    false,
                ),
                sampler: peniko::ImageSampler {
                    x_extend: peniko::Extend::Pad,
                    y_extend: peniko::Extend::Pad,
                    quality: peniko::ImageQuality::Medium,
                    alpha: 1.0,
                },
            });
            self.scene.fill_rect(&kurbo::Rect::new(
                0.0,
                0.0,
                f64::from(kept.size.width),
                f64::from(kept.size.height),
            ));
        }
        self.scene.set_transform(Affine::IDENTITY);
        timer.built_scene();
        self.renderer
            .render(
                &self.scene,
                &mut self.resources,
                &mut encoder,
                vello_gpu::RenderTarget {
                    view: &view,
                    depth_view: None,
                },
                &texture_bindings,
                vello_gpu::RenderOptions::default(),
            )
            .map_err(|error| NotPresented::Refused(error.to_string()))?;
        timer.rendered();
        target.keep_readable(&mut encoder, texture.texture());
        self.queue.submit([encoder.finish()]);
        timer.submitted(&self.device, &self.queue);
        texture.present(&self.queue);
        timer.presented();
        Ok(())
    }
}
