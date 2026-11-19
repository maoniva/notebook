mod measuring;
mod platform_surface;
mod surface;

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize, GlyphRun};
use geometry::Scale;
use vello_cpu::kurbo::{self, Affine};
use vello_cpu::peniko;

pub use surface::GraphicsCardSurface;

use crate::display_list_drawing::{PreparedFonts, VelloCanvas, draw_display_list, vello_glyphs};
use measuring::MeasuredRenderer;

const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const FIRST_SIZE: FrameSize = FrameSize {
    width: 1,
    height: 1,
};

/// Why the graphics card cannot draw: there is none the graphics library can use, or it refused a device or a
/// surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsCardUnavailable {
    /// What failed, as the graphics library said it.
    pub reason: String,
}

impl std::fmt::Display for GraphicsCardUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the graphics card cannot draw: {}", self.reason)
    }
}

impl std::error::Error for GraphicsCardUnavailable {}

fn unavailable(reason: impl std::fmt::Display) -> GraphicsCardUnavailable {
    GraphicsCardUnavailable {
        reason: reason.to_string(),
    }
}

/// Why a frame did not reach the surface, which leaves the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The surface gave no texture to draw onto, as when it was lost or changed size; it is set up again for the
    /// next frame.
    NoSurfaceTexture,
    /// The renderer refused the frame.
    Refused(String),
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoSurfaceTexture => "reason=no_surface_texture".to_owned(),
            Self::Refused(why) => format!("reason=refused {why}"),
        }
    }
}

/// The graphics card being made ready on a thread of its own: the device, and the renderer with its shaders
/// compiled, while the program does what it must before its first frame.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<GraphicsCardRenderer, GraphicsCardUnavailable>>,
}

impl RendererPreparation {
    /// Starts making the graphics card ready.
    #[must_use]
    pub fn start() -> Self {
        Self {
            thread: std::thread::spawn(GraphicsCardRenderer::prepare),
        }
    }

    /// Waits for the graphics card to be ready, and gives the renderer.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when no graphics card can draw.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        self.thread
            .join()
            .unwrap_or_else(|_| Err(unavailable("making the graphics card ready panicked")))
    }
}

/// Draws display lists onto surfaces of the graphics card with `vello_gpu`, and presents them there, keeping its
/// compiled shaders and what it prepared for each font between frames.
///
/// Each frame is drawn onto the surface's next texture, at the surface's size, and presented. When the surface's
/// layer presents with the platform's transaction, the frame reaches the screen with the commit that follows.
pub struct GraphicsCardRenderer {
    instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    vello_gpu: Option<(vello_gpu::Renderer, vello_gpu::Resources)>,
    scene: vello_gpu::Scene,
    fonts: PreparedFonts,
    measured: Option<MeasuredRenderer>,
    preparation_times: PreparationTimes,
}

/// How long making the graphics card ready took, on its own thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Finding the graphics card and making a device of it.
    pub device: Duration,
    /// Making the renderer, which compiles its shaders, or finds them in the platform's cache.
    pub shaders: Duration,
}

impl std::fmt::Debug for GraphicsCardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardRenderer")
            .field("adapter", &self.device)
            .field("font_count", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

impl GraphicsCardRenderer {
    fn prepare() -> Result<Self, GraphicsCardUnavailable> {
        let started = Instant::now();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(unavailable)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(unavailable)?;
        let device_made = Instant::now();
        let measured = MeasuredRenderer::chosen(&device);
        let vello_gpu = measured.is_none().then(|| {
            vello_gpu::Renderer::new(
                &device,
                &queue,
                &vello_gpu::RenderTargetConfig {
                    format: SURFACE_FORMAT,
                    width: FIRST_SIZE.width,
                    height: FIRST_SIZE.height,
                },
            )
        });
        Ok(Self {
            instance,
            device,
            queue,
            vello_gpu,
            scene: vello_gpu::Scene::new(FIRST_SIZE.width, FIRST_SIZE.height),
            fonts: PreparedFonts::default(),
            measured,
            preparation_times: PreparationTimes {
                device: device_made - started,
                shaders: device_made.elapsed(),
            },
        })
    }

    /// A surface off the screen of `size` device pixels, whose frames are kept to be read back with
    /// [`GraphicsCardSurface::read_last_frame`], for a check of the pixels the graphics card draws.
    #[must_use]
    pub fn off_screen_surface(&self, size: FrameSize) -> GraphicsCardSurface {
        GraphicsCardSurface::off_screen(&self.device, size)
    }

    /// The vello renderer that draws, as the frame log names it.
    #[must_use]
    pub const fn renderer_name(&self) -> &'static str {
        match &self.measured {
            None => "vello_gpu",
            Some(measured) => measured.name(),
        }
    }

    /// How long making the graphics card ready took, on its own thread.
    #[must_use]
    pub const fn preparation_times(&self) -> PreparationTimes {
        self.preparation_times
    }

    fn draw_with_vello_gpu(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        frame: &mut measuring::MeasuredFrame<'_>,
    ) -> Result<(), NotPresented> {
        let (size, encoder, view) = (frame.size, &mut *frame.encoder, frame.view);
        let Some((renderer, resources)) = self.vello_gpu.as_mut() else {
            return Err(NotPresented::Refused("no vello_gpu renderer".to_owned()));
        };
        self.scene.reset_and_resize(size.width, size.height);
        let mut canvas = GraphicsCardCanvas {
            scene: &mut self.scene,
            resources,
        };
        let _skipped_glyph_count =
            draw_display_list(&mut canvas, &mut self.fonts, display_list, scale);
        renderer
            .render(
                &self.scene,
                resources,
                encoder,
                vello_gpu::RenderTarget {
                    view,
                    depth_view: None,
                },
                &vello_gpu::TextureBindings::new(),
                vello_gpu::RenderOptions::default(),
            )
            .map_err(|error| NotPresented::Refused(error.to_string()))
    }
}

impl FrameRenderer for GraphicsCardRenderer {
    type Target = GraphicsCardSurface;
    type NotDrawn = NotPresented;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        let texture = target.next_texture()?;
        let view = texture
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut frame = measuring::MeasuredFrame {
            device: &self.device.clone(),
            queue: &self.queue.clone(),
            encoder: &mut encoder,
            size: target.size(),
            view: &view,
        };
        if let Some(measured) = self.measured.as_mut() {
            measured.draw(&mut frame, display_list, scale)?;
        } else {
            self.draw_with_vello_gpu(display_list, scale, &mut frame)?;
        }
        target.keep_readable(&mut encoder, texture.texture());
        self.queue.submit([encoder.finish()]);
        texture.present(&self.queue);
        Ok(())
    }
}

struct GraphicsCardCanvas<'a> {
    scene: &'a mut vello_gpu::Scene,
    resources: &'a mut vello_gpu::Resources,
}

impl VelloCanvas for GraphicsCardCanvas<'_> {
    fn set_transform(&mut self, transform: Affine) {
        self.scene.set_transform(transform);
    }

    fn set_paint(&mut self, colour: peniko::Color) {
        self.scene.set_paint(colour);
    }

    fn fill_rect(&mut self, rect: &kurbo::Rect) {
        self.scene.fill_rect(rect);
    }

    fn fill_path(&mut self, path: &kurbo::BezPath) {
        self.scene.fill_path(path);
    }

    fn fill_glyphs(&mut self, font: &peniko::FontData, glyph_run: &GlyphRun) -> usize {
        self.scene
            .glyph_run(self.resources, font)
            .font_size(glyph_run.font_size)
            .normalized_coords(&glyph_run.normalized_coords)
            .hint(true)
            .fill_glyphs(vello_glyphs(glyph_run))
            .map_or_else(|error| error.skipped_count, |()| 0)
    }
}
