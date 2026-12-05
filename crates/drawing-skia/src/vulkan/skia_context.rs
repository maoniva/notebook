use std::ffi::c_void;
use std::path::PathBuf;

use ash::vk::Handle;
use skia_safe::gpu::vk::{self as skia_vk, GetProcOf};
use skia_safe::gpu::{
    self, ContextOptions, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts,
};
use skia_safe::{ColorType, Surface};

use super::device::VulkanDevice;
use super::kept_pipelines::KeptPipelines;
use super::swapchain::AcquiredImage;

/// Skia's Ganesh context, with the pipelines it keeps between launches when it keeps them, which it is dropped
/// before. Every Skia object made on it here is a surface that lives for one frame and is dropped inside this crate,
/// so nothing holds the context once this is dropped.
pub struct GaneshContext {
    context: DirectContext,
    kept_pipelines: Option<Box<KeptPipelines>>,
    pipelines_written_when_last_kept: usize,
}

impl GaneshContext {
    /// The context, to draw with.
    pub const fn context(&mut self) -> &mut DirectContext {
        &mut self.context
    }

    /// Writes Vulkan's pipeline cache to the folder pipelines are kept in, when one was given and Skia has compiled
    /// a pipeline since it was last written, which costs nothing otherwise. Skia writes the shaders it compiles as it
    /// compiles them.
    pub fn keep_pipelines(&mut self) {
        let Some(kept_pipelines) = &self.kept_pipelines else {
            return;
        };
        let compiled_since = kept_pipelines.written() != self.pipelines_written_when_last_kept;
        let vulkan_has_new = self.context.can_detect_new_vk_pipeline_cache_data()
            && self.context.has_new_vk_pipeline_cache_data();
        if compiled_since || vulkan_has_new {
            self.context.store_vk_pipeline_cache_data();
            self.pipelines_written_when_last_kept = kept_pipelines.written();
        }
    }

    /// How many kept pipelines were read from the folder they are kept in, in place of compiling them.
    pub fn kept_pipelines_read(&self) -> usize {
        self.kept_pipelines.as_ref().map_or(0, |kept| kept.read())
    }
}

/// Skia's Ganesh context on the device's instance, device and queue, which keeps its pipelines in `pipeline_folder`
/// when it is given, on a target where they can be kept.
///
/// # Errors
///
/// Returns what failed when Skia refuses the device.
pub fn graphics_card_context(
    device: &VulkanDevice,
    pipeline_folder: Option<PathBuf>,
) -> Result<GaneshContext, String> {
    let entry = device.entry();
    let instance = device.instance();
    let get_proc = |of: GetProcOf| {
        let found = match of {
            // SAFETY: Skia asks only while it makes the context, with a live instance or none and a name it holds.
            GetProcOf::Instance(instance, name) => unsafe {
                entry.get_instance_proc_addr(ash::vk::Instance::from_raw(instance as u64), name)
            },
            // SAFETY: Skia asks only while it makes the context, with the live device and a name it holds.
            GetProcOf::Device(skia_device, name) => unsafe {
                (instance.fp_v1_0().get_device_proc_addr)(
                    ash::vk::Device::from_raw(skia_device as u64),
                    name,
                )
            },
        };
        found.map_or(std::ptr::null(), |function| function as *const c_void)
    };
    let version = device.api_version();
    let builder = skia_vk::BackendContext::new_builder(
        instance.handle().as_raw() as skia_vk::Instance,
        device.physical_device().as_raw() as skia_vk::PhysicalDevice,
        device.device().handle().as_raw() as skia_vk::Device,
        (
            device.queue().as_raw() as skia_vk::Queue,
            device.queue_family() as usize,
        ),
        &get_proc,
        Some(skia_vk::Version::from((
            ash::vk::api_version_major(version) as usize,
            ash::vk::api_version_minor(version) as usize,
            ash::vk::api_version_patch(version) as usize,
        ))),
    )
    .with_extensions(&["VK_KHR_surface"], &["VK_KHR_swapchain"]);
    // SAFETY: the instance, physical device, device and queue are the device's, which outlives the context: every
    // holder of the context also holds the device behind an `Arc`, dropped after it. No device features are given.
    let backend = unsafe { builder.build() };
    let mut options = ContextOptions::new();
    let mut kept_pipelines = pipeline_folder.and_then(KeptPipelines::in_folder);
    if let Some(kept_pipelines) = &mut kept_pipelines {
        // SAFETY: the context is made into a `GaneshContext` beside them, which drops it first.
        unsafe { kept_pipelines.hand_to(&mut options) };
    }
    let context = direct_contexts::make_vulkan(&backend, &options)
        .ok_or_else(|| "Skia made no context on the device".to_owned())?;
    Ok(GaneshContext {
        context,
        kept_pipelines,
        pipelines_written_when_last_kept: 0,
    })
}

/// A Skia surface whose pixels are the swapchain's image `acquired`, which the caller presents once Skia has drawn
/// and flushed it.
pub fn surface_of_swapchain_image(
    context: &mut DirectContext,
    acquired: &AcquiredImage,
) -> Option<Surface> {
    let (format, color_type) = match acquired.format {
        ash::vk::Format::B8G8R8A8_UNORM => (skia_vk::Format::B8G8R8A8_UNORM, ColorType::BGRA8888),
        ash::vk::Format::R8G8B8A8_UNORM => (skia_vk::Format::R8G8B8A8_UNORM, ColorType::RGBA8888),
        _ => return None,
    };
    // SAFETY: the image is the swapchain's, which outlives this surface: the surface is dropped once its frame is
    // flushed, before the swapchain is made again or dropped.
    let mut image_info = unsafe {
        skia_vk::ImageInfo::new(
            acquired.image.as_raw() as skia_vk::Image,
            skia_vk::Alloc::default(),
            skia_vk::ImageTiling::OPTIMAL,
            skia_vk::ImageLayout::UNDEFINED,
            format,
            1,
            None,
            None,
            None,
            None,
        )
    };
    image_info.image_usage_flags = acquired.usage.as_raw();
    let render_target = backend_render_targets::make_vk(
        (
            i32::try_from(acquired.extent.width).ok()?,
            i32::try_from(acquired.extent.height).ok()?,
        ),
        &image_info,
    );
    gpu::surfaces::wrap_backend_render_target(
        context,
        &render_target,
        SurfaceOrigin::TopLeft,
        color_type,
        None,
        None,
    )
}

/// Flushes what Skia drew onto `surface`, leaving its image ready to present, and waits until the graphics card has
/// drawn it.
///
/// # Errors
///
/// Returns what failed when Skia could not flush the frame, whose image must then not be presented.
pub fn flush_for_presenting(
    context: &mut DirectContext,
    surface: &mut Surface,
    queue_family: u32,
) -> Result<(), String> {
    let present_state = gpu::vk::mutable_texture_states::new_vulkan(
        skia_vk::ImageLayout::PRESENT_SRC_KHR,
        queue_family,
    );
    context
        .flush_surface_with_texture_state(surface, &gpu::FlushInfo::default(), Some(&present_state))
        .map_err(|error| format!("Skia could not flush the frame: {error:?}"))?;
    if context.submit(gpu::SubmitInfo {
        sync: gpu::SyncCpu::Yes,
        ..gpu::SubmitInfo::default()
    }) {
        Ok(())
    } else {
        Err("Skia could not submit the frame".to_owned())
    }
}
