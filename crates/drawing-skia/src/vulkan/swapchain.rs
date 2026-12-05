use std::sync::Arc;

use ash::vk;

use super::device::VulkanDevice;
use super::window_surface::{WindowHandles, make_window_surface};

const FORMATS_DRAWN: [vk::Format; 2] = [vk::Format::B8G8R8A8_UNORM, vk::Format::R8G8B8A8_UNORM];
const USAGE_SKIA_WRAPS_AND_READS_BACK: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::COLOR_ATTACHMENT.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw()
        | vk::ImageUsageFlags::TRANSFER_DST.as_raw(),
);

/// What the swapchain's images are made for: their size in device pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwapchainSettings {
    /// The width and height asked for, in device pixels, which the window may overrule with its own size.
    pub extent: vk::Extent2D,
}

/// One image of the swapchain, acquired for the next frame.
#[derive(Clone, Copy, Debug)]
pub struct AcquiredImage {
    /// Its place among the swapchain's images, which presenting names.
    pub index: u32,
    /// The image.
    pub image: vk::Image,
    /// Its format, one of those Skia draws.
    pub format: vk::Format,
    /// What it was made for.
    pub usage: vk::ImageUsageFlags,
    /// Its size in device pixels.
    pub extent: vk::Extent2D,
    /// Whether the window would take a swapchain made again better, after this frame.
    pub suboptimal: bool,
}

/// A swapchain of our own on a window's surface: the images frames are drawn into, each presented on the window
/// when drawn. It keeps the window alive, and is made again when the window's size changes or its surface is lost.
pub struct Swapchain {
    device: Arc<VulkanDevice>,
    surface_functions: ash::khr::surface::Instance,
    device_functions: ash::khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    handle: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    extent: vk::Extent2D,
    acquired: vk::Fence,
    window: Box<dyn WindowHandles>,
}

impl std::fmt::Debug for Swapchain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Swapchain")
            .field("format", &self.format)
            .field("extent", &self.extent)
            .field("image_count", &self.images.len())
            .finish_non_exhaustive()
    }
}

/// Why the swapchain gave no image, or did not present one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwapchainFailure {
    /// The window changed, and the swapchain must be made again for it.
    OutOfDate,
    /// The window's surface was lost, and must be made again with the swapchain.
    SurfaceLost,
    /// Vulkan failed otherwise.
    Failed(vk::Result),
}

impl SwapchainFailure {
    const fn of(result: vk::Result) -> Self {
        match result {
            vk::Result::ERROR_OUT_OF_DATE_KHR | vk::Result::SUBOPTIMAL_KHR => Self::OutOfDate,
            vk::Result::ERROR_SURFACE_LOST_KHR => Self::SurfaceLost,
            other => Self::Failed(other),
        }
    }

    /// The failure, as the frame log writes it.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::OutOfDate => "OutOfDate".to_owned(),
            Self::SurfaceLost => "SurfaceLost".to_owned(),
            Self::Failed(result) => format!("{result:?}"),
        }
    }
}

impl Swapchain {
    /// Makes a surface of `window` and a swapchain on it.
    ///
    /// # Errors
    ///
    /// Returns what failed when the device's queue cannot present to the window, the window takes none of the
    /// formats Skia draws, or Vulkan refuses the surface or the swapchain.
    pub fn new(
        device: Arc<VulkanDevice>,
        window: Box<dyn WindowHandles>,
        settings: SwapchainSettings,
    ) -> Result<Self, String> {
        let surface_functions = ash::khr::surface::Instance::new(device.entry(), device.instance());
        let device_functions = ash::khr::swapchain::Device::new(device.instance(), device.device());
        // SAFETY: the device is alive, and the call only makes an object of its own.
        let acquired = unsafe {
            device
                .device()
                .create_fence(&vk::FenceCreateInfo::default(), None)
        }
        .map_err(|error| format!("Vulkan made no fence: {error}"))?;
        let mut swapchain = Self {
            surface: vk::SurfaceKHR::null(),
            handle: vk::SwapchainKHR::null(),
            images: Vec::new(),
            format: vk::Format::UNDEFINED,
            usage: vk::ImageUsageFlags::empty(),
            extent: settings.extent,
            device,
            surface_functions,
            device_functions,
            acquired,
            window,
        };
        swapchain.make_surface()?;
        swapchain.make_again(settings)?;
        Ok(swapchain)
    }

    /// The size of the swapchain's images, in device pixels.
    pub const fn extent(&self) -> vk::Extent2D {
        self.extent
    }

    fn make_surface(&mut self) -> Result<(), String> {
        let surface = make_window_surface(&self.device, &*self.window)?;
        // SAFETY: the surface was just made on the device's instance, and the queue family is the device's.
        let supported = unsafe {
            self.surface_functions.get_physical_device_surface_support(
                self.device.physical_device(),
                self.device.queue_family(),
                surface,
            )
        };
        if supported != Ok(true) {
            // SAFETY: the surface was just made, and nothing uses it.
            unsafe { self.surface_functions.destroy_surface(surface, None) };
            return Err(format!(
                "{} cannot present to this window",
                self.device.card().name
            ));
        }
        self.surface = surface;
        Ok(())
    }

    /// Makes the swapchain again for `settings`, and the window's surface first when it was lost.
    ///
    /// # Errors
    ///
    /// Returns what failed when Vulkan refuses the surface or the swapchain.
    pub fn make_again_after(
        &mut self,
        failure: SwapchainFailure,
        settings: SwapchainSettings,
    ) -> Result<(), String> {
        if failure == SwapchainFailure::SurfaceLost {
            self.destroy_swapchain();
            // SAFETY: no swapchain is left on the surface, and the device is idle.
            unsafe { self.surface_functions.destroy_surface(self.surface, None) };
            self.surface = vk::SurfaceKHR::null();
            self.make_surface()?;
        }
        self.make_again(settings)
    }

    /// Makes the swapchain again for `settings`, retiring the one before.
    ///
    /// # Errors
    ///
    /// Returns what failed when the window takes none of the formats Skia draws, or Vulkan refuses the swapchain.
    pub fn make_again(&mut self, settings: SwapchainSettings) -> Result<(), String> {
        let chosen = self.choose(settings)?;
        let create_info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(chosen.image_count)
            .image_format(chosen.format.format)
            .image_color_space(chosen.format.color_space)
            .image_extent(chosen.extent)
            .image_array_layers(1)
            .image_usage(USAGE_SKIA_WRAPS_AND_READS_BACK)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(chosen.transform)
            .composite_alpha(chosen.composite_alpha)
            .present_mode(chosen.present_mode)
            .clipped(true)
            .old_swapchain(self.handle);
        self.device.wait_until_idle();
        // SAFETY: the surface is alive, the old swapchain is this surface's and the device is idle, so none of its
        // images is in use; the create info lives until the call returns.
        let handle = unsafe { self.device_functions.create_swapchain(&create_info, None) }
            .map_err(|error| format!("Vulkan made no swapchain: {error}"));
        self.destroy_swapchain();
        self.handle = handle?;
        // SAFETY: the swapchain was just made.
        self.images = unsafe { self.device_functions.get_swapchain_images(self.handle) }
            .map_err(|error| format!("the swapchain has no images: {error}"))?;
        self.format = chosen.format.format;
        self.usage = USAGE_SKIA_WRAPS_AND_READS_BACK;
        self.extent = chosen.extent;
        Ok(())
    }

    fn choose(&self, settings: SwapchainSettings) -> Result<Chosen, String> {
        let (physical_device, surface) = (self.device.physical_device(), self.surface);
        // SAFETY: the surface is alive and on the device's instance, and these calls only read about it.
        let (capabilities, formats, present_modes) = unsafe {
            (
                self.surface_functions
                    .get_physical_device_surface_capabilities(physical_device, surface),
                self.surface_functions
                    .get_physical_device_surface_formats(physical_device, surface),
                self.surface_functions
                    .get_physical_device_surface_present_modes(physical_device, surface),
            )
        };
        let capabilities =
            capabilities.map_err(|error| format!("the surface has no capabilities: {error}"))?;
        let formats = formats.map_err(|error| format!("the surface lists no formats: {error}"))?;
        if !capabilities
            .supported_usage_flags
            .contains(USAGE_SKIA_WRAPS_AND_READS_BACK)
        {
            return Err(format!(
                "the window's images cannot be made for {USAGE_SKIA_WRAPS_AND_READS_BACK:?}, only {:?}",
                capabilities.supported_usage_flags
            ));
        }
        Ok(Chosen {
            format: format_drawn(&formats)?,
            present_mode: if present_modes
                .unwrap_or_default()
                .contains(&vk::PresentModeKHR::MAILBOX)
            {
                vk::PresentModeKHR::MAILBOX
            } else {
                vk::PresentModeKHR::FIFO
            },
            extent: image_extent(&capabilities, settings.extent),
            composite_alpha: composite_alpha(&capabilities),
            image_count: if capabilities.max_image_count == 0 {
                capabilities.min_image_count + 1
            } else {
                (capabilities.min_image_count + 1).min(capabilities.max_image_count)
            },
            transform: capabilities.current_transform,
        })
    }

    /// Acquires the next image to draw a frame into, waiting until the window lets it go.
    ///
    /// # Errors
    ///
    /// Returns why no image was acquired, such as that the swapchain must be made again first.
    pub fn acquire(&mut self) -> Result<AcquiredImage, SwapchainFailure> {
        if self.handle == vk::SwapchainKHR::null() {
            return Err(SwapchainFailure::OutOfDate);
        }
        // SAFETY: the swapchain and the fence are alive, and the fence is unsignalled: it is reset after each wait.
        let (index, suboptimal) = unsafe {
            self.device_functions.acquire_next_image(
                self.handle,
                u64::MAX,
                vk::Semaphore::null(),
                self.acquired,
            )
        }
        .map_err(SwapchainFailure::of)?;
        let device = self.device.device();
        // SAFETY: the fence is signalled by the acquire just made, and is reset for the next.
        unsafe {
            device
                .wait_for_fences(&[self.acquired], true, u64::MAX)
                .and_then(|()| device.reset_fences(&[self.acquired]))
        }
        .map_err(SwapchainFailure::Failed)?;
        Ok(AcquiredImage {
            index,
            image: self.images[index as usize],
            format: self.format,
            usage: self.usage,
            extent: self.extent,
            suboptimal,
        })
    }

    /// Presents the image `acquired`, which the graphics card has finished drawing, and says whether the swapchain
    /// should be made again before the next frame. An image drawn for a size the window no longer has is not
    /// presented.
    ///
    /// # Errors
    ///
    /// Returns why the image was not presented, such as that the window's size changed while it was drawn.
    pub fn present(&mut self, acquired: AcquiredImage) -> Result<bool, SwapchainFailure> {
        // SAFETY: the surface is alive and on the device's instance, and the call only reads about it.
        let capabilities = unsafe {
            self.surface_functions
                .get_physical_device_surface_capabilities(
                    self.device.physical_device(),
                    self.surface,
                )
        }
        .map_err(SwapchainFailure::of)?;
        let window_extent = capabilities.current_extent;
        if window_extent.width != u32::MAX && window_extent != acquired.extent {
            return Err(SwapchainFailure::OutOfDate);
        }
        let swapchains = [self.handle];
        let indices = [acquired.index];
        let present_info = vk::PresentInfoKHR::default()
            .swapchains(&swapchains)
            .image_indices(&indices);
        // SAFETY: the image was acquired from this swapchain, and the frame drawn into it was waited for, so no
        // semaphore need be waited on; the present info lives until the call returns.
        let suboptimal = unsafe {
            self.device_functions
                .queue_present(self.device.queue(), &present_info)
        }
        .map_err(SwapchainFailure::of)?;
        Ok(suboptimal || acquired.suboptimal)
    }

    fn destroy_swapchain(&mut self) {
        if self.handle == vk::SwapchainKHR::null() {
            return;
        }
        self.device.wait_until_idle();
        // SAFETY: the device is idle, so none of the swapchain's images is in use, and every Skia surface on them is
        // dropped after its frame.
        unsafe { self.device_functions.destroy_swapchain(self.handle, None) };
        self.handle = vk::SwapchainKHR::null();
        self.images.clear();
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.destroy_swapchain();
        // SAFETY: the swapchain on the surface is destroyed, the fence is not waited on, and the window, which the
        // surface was made of, is dropped only after this.
        unsafe {
            self.surface_functions.destroy_surface(self.surface, None);
            self.device.device().destroy_fence(self.acquired, None);
        }
    }
}

struct Chosen {
    format: vk::SurfaceFormatKHR,
    present_mode: vk::PresentModeKHR,
    extent: vk::Extent2D,
    composite_alpha: vk::CompositeAlphaFlagsKHR,
    image_count: u32,
    transform: vk::SurfaceTransformFlagsKHR,
}

fn format_drawn(formats: &[vk::SurfaceFormatKHR]) -> Result<vk::SurfaceFormatKHR, String> {
    FORMATS_DRAWN
        .into_iter()
        .find_map(|drawn| {
            formats
                .iter()
                .find(|offered| offered.format == drawn)
                .copied()
        })
        .ok_or_else(|| {
            format!(
                "this window takes none of the formats drawn, {FORMATS_DRAWN:?}, only {:?}",
                formats
                    .iter()
                    .map(|offered| offered.format)
                    .collect::<Vec<_>>()
            )
        })
}

fn composite_alpha(capabilities: &vk::SurfaceCapabilitiesKHR) -> vk::CompositeAlphaFlagsKHR {
    [
        vk::CompositeAlphaFlagsKHR::OPAQUE,
        vk::CompositeAlphaFlagsKHR::INHERIT,
        vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
    ]
    .into_iter()
    .find(|alpha| capabilities.supported_composite_alpha.contains(*alpha))
    .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE)
}

fn image_extent(capabilities: &vk::SurfaceCapabilitiesKHR, asked: vk::Extent2D) -> vk::Extent2D {
    if capabilities.current_extent.width != u32::MAX {
        return capabilities.current_extent;
    }
    vk::Extent2D {
        width: asked.width.clamp(
            capabilities.min_image_extent.width,
            capabilities.max_image_extent.width,
        ),
        height: asked.height.clamp(
            capabilities.min_image_extent.height,
            capabilities.max_image_extent.height,
        ),
    }
}
