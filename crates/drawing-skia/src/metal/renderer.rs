use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize, KeptImageCounts, KeptImagesToLetGo};
use geometry::Scale;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCommandQueue, MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor,
    MTLTextureUsage,
};
use skia_safe::gpu::{
    self, DirectContext, PurgeResourceOptions, SurfaceOrigin, SyncCpu, backend_render_targets, mtl,
};
use skia_safe::image::CachingHint;
use skia_safe::{Canvas, Color, ColorType, Surface};

use super::device::MetalDevice;
use super::texture::{DrawnFrame, MetalTexture, TextureLike};
use super::watched_command_queue::CommandWatcher;
use crate::frame_drawing::FrameDrawing;
use crate::{BandLength, Image, ImageSize, LayerGroupDrawing};

/// The longest side of a texture [`GraphicsCardRenderer::off_screen_texture`] makes, in device pixels.
///
/// It is the longest side of a 2D texture on every Apple device that runs Metal, the oldest iPhones among them.
pub const LONGEST_TEXTURE_SIDE: usize = 8_192;

/// Why the graphics card cannot draw: Metal has no device, or Skia refused a context for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsCardUnavailable {
    /// What failed.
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

/// Why a frame was not drawn onto a texture, which keeps what it held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDrawn {
    /// Skia could not draw onto the texture, which is not one of its format or usage.
    TextureNotDrawable,
    /// Skia drew the frame but could not hand its commands to the graphics card.
    NotSubmitted,
}

impl NotDrawn {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub const fn reason(&self) -> &'static str {
        match self {
            Self::TextureNotDrawable => "reason=texture_not_drawable",
            Self::NotSubmitted => "reason=not_submitted",
        }
    }
}

/// How long making the graphics card ready took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Finding the Metal device and making its command queue, on a thread of its own.
    pub device: Duration,
    /// Making Skia's context for the device, on the thread that draws.
    pub context: Duration,
}

/// The device a renderer draws with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// Its name, as Metal gives it.
    pub name: String,
    /// Whether it is a software driver, which draws on the processor: never, on Metal.
    pub is_software_driver: bool,
}

/// Draws display lists onto Metal textures with Skia's Ganesh engine, keeping one Skia context, made from a Metal
/// device and a command queue, and the typefaces and shadow images it made, between frames.
///
/// Glyphs are drawn by the platform's own font machinery, Core Text on Apple's platforms, and a font mapped from a
/// file is opened from its file. Each frame is drawn onto its texture, read back when the texture is kept readable,
/// and its commands handed to the command queue. Presenting the texture is left to the caller, which orders it after
/// the frame's commands on [`Self::command_queue`].
pub struct GraphicsCardRenderer {
    frame_drawing: FrameDrawing,
    context: DirectContext,
    metal: MetalDevice,
    preparation_times: PreparationTimes,
}

impl std::fmt::Debug for GraphicsCardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardRenderer")
            .field("device", &self.metal.name())
            .field("frame_drawing", &self.frame_drawing)
            .finish_non_exhaustive()
    }
}

impl GraphicsCardRenderer {
    /// The Metal device frames are drawn with, for a layer to give its drawables from.
    #[must_use]
    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        self.metal.device()
    }

    /// The command queue each frame's commands go to, for the caller to present a texture after them.
    #[must_use]
    pub fn command_queue(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
        self.metal.command_queue().as_command_queue()
    }

    /// Tells `watcher` of every command buffer made on [`Self::command_queue`] from now on, by Skia or by the caller,
    /// and how each ended, those made before too: Metal fails commands after the frame they draw was handed over, so
    /// [`FrameRenderer::draw_frame`] cannot tell of it. Only the first watcher given is told.
    pub fn watch_commands(&self, watcher: Arc<dyn CommandWatcher>) {
        self.metal.command_queue().watch(watcher);
    }

    /// Lets go of everything drawn on the graphics card and kept there, for after commands failed, which may have left
    /// any of it undrawn: every kept image, as [`FrameRenderer::let_go_of_kept_images`] does, and what Skia keeps for
    /// itself, its glyphs among it.
    pub fn let_go_after_failed_commands(&mut self) {
        self.let_go_of_kept_images(KeptImagesToLetGo::All);
        self.context.free_gpu_resources();
    }

    /// Draws the frames from now on straight through or from kept images. Until it is called they are drawn straight
    /// through. What is kept stays kept either way.
    pub const fn set_layer_group_drawing(&mut self, layer_group_drawing: LayerGroupDrawing) {
        self.frame_drawing
            .set_layer_group_drawing(layer_group_drawing);
    }

    /// Keeps each layer larger than the frame that is drawn from now on as bands of `band_length`, in place of the 256
    /// points a renderer starts with. A layer kept already keeps the bands it has.
    pub const fn set_band_length(&mut self, band_length: BandLength) {
        self.frame_drawing.set_band_length(band_length);
    }

    /// What the last frame did with its kept images, over all its stretches, and the bytes kept now, for the frame log,
    /// or none while frames are drawn straight through.
    #[must_use]
    pub fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        self.frame_drawing.kept_image_counts()
    }

    /// How many bytes the program holds on the graphics card now, as Metal counts them: every kept image, Skia's own
    /// caches and the drawables of its layers among them.
    #[must_use]
    pub fn bytes_on_the_graphics_card(&self) -> usize {
        self.metal.device().currentAllocatedSize()
    }

    /// How long making the graphics card ready took.
    #[must_use]
    pub const fn preparation_times(&self) -> PreparationTimes {
        self.preparation_times
    }

    /// A texture of `size` device pixels that no layer shows, made as a layer's drawable is, to draw a frame onto
    /// off the screen, or none when either side is longer than [`LONGEST_TEXTURE_SIDE`] or the device makes none.
    #[must_use]
    pub fn off_screen_texture(&self, size: FrameSize) -> Option<MetalTexture> {
        self.off_screen_texture_like(TextureLike {
            size,
            pixel_format: MTLPixelFormat::BGRA8Unorm,
        })
    }

    /// A texture that no layer shows, made as `like` says, to draw a frame onto off the screen, such as a warm-up,
    /// or none when either side is longer than [`LONGEST_TEXTURE_SIDE`] or the device makes none.
    #[must_use]
    pub fn off_screen_texture_like(&self, like: TextureLike) -> Option<MetalTexture> {
        let (width, height) = (
            usize::from(like.size.width.max(1)),
            usize::from(like.size.height.max(1)),
        );
        if width.max(height) > LONGEST_TEXTURE_SIDE {
            return None;
        }
        // SAFETY: the pixel format is one Metal defines, and the width and height are at most 8,192, the longest
        // side of a 2D texture on every Apple device that runs Metal.
        let descriptor = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                like.pixel_format,
                width,
                height,
                false,
            )
        };
        descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        descriptor.setStorageMode(MTLStorageMode::Private);
        self.metal
            .device()
            .newTextureWithDescriptor(&descriptor)
            .map(MetalTexture::new)
    }

    /// Warms up as [`FrameRenderer::warm_up`] does, for frames onto a texture made as `like` says, such as a layer's
    /// drawables, without one to hand.
    ///
    /// # Errors
    ///
    /// Returns [`NotDrawn`] when the device made no texture, or Skia did not draw onto it.
    pub fn warm_up_like(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        like: TextureLike,
    ) -> Result<(), NotDrawn> {
        crate::warm_up::warm_up_like_texture(self, display_list, scale, like)
    }

    /// The device frames are drawn with.
    #[must_use]
    pub fn adapter(&self) -> Adapter {
        Adapter {
            name: self.metal.name(),
            is_software_driver: false,
        }
    }
}

impl FrameRenderer for GraphicsCardRenderer {
    type Target = MetalTexture;
    type NotDrawn = NotDrawn;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut MetalTexture,
    ) -> Result<(), NotDrawn> {
        self.draw_onto(target, |canvas, frame_drawing| {
            frame_drawing.draw(canvas, display_list, scale);
        })
        .inspect_err(|_| {
            self.frame_drawing
                .let_go_of_kept_images(KeptImagesToLetGo::All);
        })
    }

    fn start_frame_in_stretches(&mut self, stretches: usize) {
        self.frame_drawing.start_frame_in_stretches(stretches);
    }

    fn let_go_of_kept_images(&mut self, which: KeptImagesToLetGo) {
        self.frame_drawing.let_go_of_kept_images(which);
        self.wait_for_frames_that_hold_images();
        self.context
            .purge_unlocked_resources(PurgeResourceOptions::ScratchResourcesOnly);
    }

    fn warm_up(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &MetalTexture,
    ) -> Result<(), NotDrawn> {
        crate::warm_up::warm_up_like_texture(self, display_list, scale, target.like())
    }
}

impl GraphicsCardRenderer {
    fn wait_for_frames_that_hold_images(&mut self) {
        self.context.submit(SyncCpu::Yes);
    }

    pub(crate) fn draw_onto(
        &mut self,
        target: &mut MetalTexture,
        draw: impl FnOnce(&Canvas, &mut FrameDrawing),
    ) -> Result<(), NotDrawn> {
        let size = target.size();
        let mut surface = self.wrapped(target)?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        draw(canvas, &mut self.frame_drawing);
        let drawn_frame = target.readable().then(|| DrawnFrame {
            copy: surface.image_snapshot(),
            size,
        });
        target.set_drawn_frame(drawn_frame);
        if self
            .context
            .flush_and_submit_surface(&mut surface, None)
            .is_err()
        {
            return Err(NotDrawn::NotSubmitted);
        }
        Ok(())
    }

    /// Reads `drawn_frame` back to memory, waiting for the graphics card to finish drawing it, or gives `None` when
    /// Skia cannot read it.
    pub fn read_back(&mut self, drawn_frame: &DrawnFrame) -> Option<Image> {
        Image::read_back_through_engine(
            ImageSize::from(drawn_frame.size),
            |info, pixels, row_bytes| {
                drawn_frame.copy.read_pixels_with_context(
                    &mut self.context,
                    info,
                    pixels,
                    row_bytes,
                    (0, 0),
                    CachingHint::Disallow,
                )
            },
        )
    }

    fn wrapped(&mut self, target: &MetalTexture) -> Result<Surface, NotDrawn> {
        let size = target.size();
        let texture = std::ptr::from_ref(target.texture());
        // SAFETY: the pointer is to a live Metal texture, which `target` keeps for the whole frame; Skia retains it
        // for as long as the texture information and the surface made from it live, both dropped within the frame.
        let texture_info = unsafe { mtl::TextureInfo::new(texture.cast()) };
        let render_target = backend_render_targets::make_mtl(
            (i32::from(size.width), i32::from(size.height)),
            &texture_info,
        );
        gpu::surfaces::wrap_backend_render_target(
            &mut self.context,
            &render_target,
            SurfaceOrigin::TopLeft,
            ColorType::BGRA8888,
            None,
            None,
        )
        .ok_or(NotDrawn::TextureNotDrawable)
    }
}

/// The graphics card being made ready.
///
/// The Metal device and its command queue are made on a thread of their own, while the program does what it must
/// before its first frame, and then Skia's context on the thread that draws, since a context stays on one thread.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<(MetalDevice, Duration), GraphicsCardUnavailable>>,
}

impl RendererPreparation {
    /// Starts making the graphics card ready.
    #[must_use]
    pub fn start() -> Self {
        Self {
            thread: std::thread::spawn(|| {
                let started = Instant::now();
                MetalDevice::new()
                    .map(|metal| (metal, started.elapsed()))
                    .map_err(unavailable)
            }),
        }
    }

    /// Waits for the device, and makes Skia's context for it on the calling thread, which then draws with it.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Metal has no device or Skia makes no context for it.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        let (metal, made_in) = self
            .thread
            .join()
            .unwrap_or_else(|_| Err(unavailable("making the Metal device panicked")))?;
        let started = Instant::now();
        let context = metal.ganesh_context().map_err(unavailable)?;
        Ok(GraphicsCardRenderer {
            context,
            frame_drawing: FrameDrawing::of_the_platform(),
            metal,
            preparation_times: PreparationTimes {
                device: made_in,
                context: started.elapsed(),
            },
        })
    }
}
