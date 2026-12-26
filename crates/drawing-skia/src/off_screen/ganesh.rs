use skia_safe::gpu::{self, Budgeted, DirectContext, SurfaceOrigin};
use skia_safe::{ImageInfo, Surface};

use crate::{Image, ImageSize};

#[cfg(feature = "metal")]
use crate::metal::MetalDevice;
#[cfg(feature = "vulkan")]
use crate::vulkan::{CardChoice, GaneshContext, VulkanDevice, graphics_card_context};

/// Skia's Ganesh context, before the device it was made on, which it is dropped before.
pub struct EngineContext {
    #[cfg(feature = "vulkan")]
    context: GaneshContext,
    #[cfg(feature = "metal")]
    context: DirectContext,
    #[cfg(feature = "vulkan")]
    device: VulkanDevice,
    #[cfg(feature = "metal")]
    device: MetalDevice,
}

impl EngineContext {
    pub const NAME: &'static str = "Ganesh";

    #[cfg(feature = "vulkan")]
    pub fn new(choice: CardChoice) -> Result<Self, String> {
        let device = VulkanDevice::new(choice)?;
        let context = graphics_card_context(&device, None, false, None)?;
        Ok(Self { context, device })
    }

    #[cfg(feature = "metal")]
    pub fn new() -> Result<Self, String> {
        let device = MetalDevice::new()?;
        let context = device.ganesh_context()?;
        Ok(Self { context, device })
    }

    #[cfg(feature = "vulkan")]
    pub fn device_name(&self) -> String {
        self.device.card().name.clone()
    }

    #[cfg(feature = "metal")]
    pub fn device_name(&self) -> String {
        self.device.name()
    }

    #[cfg(feature = "vulkan")]
    const fn direct_context(&mut self) -> &mut DirectContext {
        self.context.context()
    }

    #[cfg(feature = "metal")]
    const fn direct_context(&mut self) -> &mut DirectContext {
        &mut self.context
    }

    pub fn surface(&mut self, info: &ImageInfo) -> Option<Surface> {
        gpu::surfaces::render_target(
            self.direct_context(),
            Budgeted::Yes,
            info,
            None,
            SurfaceOrigin::TopLeft,
            None,
            false,
            None,
        )
    }

    pub fn bytes_held(&mut self) -> usize {
        self.direct_context().resource_cache_usage().resource_bytes
    }

    /// Turns what was drawn onto `surface` into the graphics card's commands, which nothing has submitted yet.
    pub fn record(&mut self, surface: &mut Surface) -> Result<(), String> {
        self.direct_context()
            .flush_surface(surface)
            .map(|_| ())
            .map_err(|error| format!("Skia could not flush the frame: {error:?}"))
    }

    pub fn submit_and_wait(&mut self) -> Result<(), String> {
        if self.direct_context().submit(gpu::SubmitInfo {
            sync: gpu::SyncCpu::Yes,
            ..gpu::SubmitInfo::default()
        }) {
            Ok(())
        } else {
            Err("Skia could not submit the frame".to_owned())
        }
    }

    pub fn read_back(&mut self, surface: &mut Surface, size: ImageSize) -> Option<Image> {
        self.direct_context().flush_and_submit().ok()?;
        Image::read_back_through_engine(size, |info, pixels, row_bytes| {
            surface.read_pixels(info, pixels, row_bytes, (0, 0))
        })
    }
}
