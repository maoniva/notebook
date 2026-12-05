use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize};
use geometry::Scale;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLPixelFormat, MTLStorageMode,
    MTLTextureDescriptor, MTLTextureUsage,
};
use skia_safe::gpu::{
    self, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts, mtl,
};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, Surface};

use super::texture::MetalTexture;
use crate::display_list_drawing::draw_display_list;
use crate::typefaces::Typefaces;
use crate::{Image, ImageSize};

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
/// device and a command queue, and the typefaces it made, between frames.
///
/// Glyphs are drawn by the platform's own font machinery, Core Text on Apple's platforms, and a font mapped from a
/// file is opened from its file. Each frame is drawn onto its texture, read back when the texture is kept readable,
/// and its commands handed to the command queue. Presenting the texture is left to the caller, which orders it after
/// the frame's commands on [`Self::command_queue`].
pub struct GraphicsCardRenderer {
    context: DirectContext,
    typefaces: Typefaces,
    command_queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    preparation_times: PreparationTimes,
}

impl std::fmt::Debug for GraphicsCardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardRenderer")
            .field("device", &self.device.name().to_string())
            .field("typefaces", &self.typefaces)
            .finish_non_exhaustive()
    }
}

impl GraphicsCardRenderer {
    /// The Metal device frames are drawn with, for a layer to give its drawables from.
    #[must_use]
    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        &self.device
    }

    /// The command queue each frame's commands go to, for the caller to present a texture after them.
    #[must_use]
    pub fn command_queue(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
        &self.command_queue
    }

    /// How long making the graphics card ready took.
    #[must_use]
    pub const fn preparation_times(&self) -> PreparationTimes {
        self.preparation_times
    }

    /// A texture of `size` device pixels that no layer shows, to draw a frame onto off the screen, such as the
    /// warm-up frame, or none when either side is longer than [`LONGEST_TEXTURE_SIDE`] or the device makes none.
    #[must_use]
    pub fn off_screen_texture(&self, size: FrameSize) -> Option<MetalTexture> {
        let (width, height) = (
            usize::from(size.width.max(1)),
            usize::from(size.height.max(1)),
        );
        if width.max(height) > LONGEST_TEXTURE_SIDE {
            return None;
        }
        // SAFETY: the pixel format is one Metal defines, and the width and height are at most 8,192, the longest
        // side of a 2D texture on every Apple device that runs Metal.
        let descriptor = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                MTLPixelFormat::BGRA8Unorm,
                width,
                height,
                false,
            )
        };
        descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        descriptor.setStorageMode(MTLStorageMode::Private);
        self.device
            .newTextureWithDescriptor(&descriptor)
            .map(MetalTexture::new)
    }

    /// The device frames are drawn with.
    #[must_use]
    pub fn adapter(&self) -> Adapter {
        Adapter {
            name: self.device.name().to_string(),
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
        let size = target.size();
        let mut surface = self.wrapped(target)?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        draw_display_list(canvas, &mut self.typefaces, display_list, scale);
        let drawn_image = target
            .readable()
            .then(|| read_back(&mut surface, size))
            .flatten();
        target.set_drawn_image(drawn_image);
        if self
            .context
            .flush_and_submit_surface(&mut surface, None)
            .is_err()
        {
            return Err(NotDrawn::NotSubmitted);
        }
        Ok(())
    }
}

impl GraphicsCardRenderer {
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

fn read_back(surface: &mut Surface, size: FrameSize) -> Option<Image> {
    let mut image = Image::blank(ImageSize {
        width: size.width,
        height: size.height,
    });
    let info = ImageInfo::new(
        (i32::from(size.width), i32::from(size.height)),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let row_bytes = usize::from(size.width) * 4;
    surface
        .read_pixels(&info, image.premultiplied_rgba_mut(), row_bytes, (0, 0))
        .then_some(image)
}

/// The graphics card being made ready.
///
/// The Metal device and its command queue are made on a thread of their own, while the program does what it must
/// before its first frame, and then Skia's context on the thread that draws, since a context stays on one thread.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<MetalDevice, GraphicsCardUnavailable>>,
}

struct MetalDevice {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    command_queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    made_in: Duration,
}

impl RendererPreparation {
    /// Starts making the graphics card ready.
    #[must_use]
    pub fn start() -> Self {
        Self {
            thread: std::thread::spawn(MetalDevice::make),
        }
    }

    /// Waits for the device, and makes Skia's context for it on the calling thread, which then draws with it.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Metal has no device or Skia makes no context for it.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        let metal = self
            .thread
            .join()
            .unwrap_or_else(|_| Err(unavailable("making the Metal device panicked")))?;
        let started = Instant::now();
        let device = Retained::as_ptr(&metal.device);
        let command_queue = Retained::as_ptr(&metal.command_queue);
        // SAFETY: both pointers are to live Metal objects, which Skia's backend context retains while it lives.
        let backend = unsafe { mtl::BackendContext::new(device.cast(), command_queue.cast()) };
        let context = direct_contexts::make_metal(&backend, None)
            .ok_or_else(|| unavailable("Skia made no context for the Metal device"))?;
        Ok(GraphicsCardRenderer {
            context,
            typefaces: Typefaces::of_the_platform(),
            command_queue: metal.command_queue,
            device: metal.device,
            preparation_times: PreparationTimes {
                device: metal.made_in,
                context: started.elapsed(),
            },
        })
    }
}

impl MetalDevice {
    fn make() -> Result<Self, GraphicsCardUnavailable> {
        let started = Instant::now();
        let device =
            MTLCreateSystemDefaultDevice().ok_or_else(|| unavailable("Metal has no device"))?;
        let command_queue = device
            .newCommandQueue()
            .ok_or_else(|| unavailable("the Metal device made no command queue"))?;
        Ok(Self {
            device,
            command_queue,
            made_in: started.elapsed(),
        })
    }
}
