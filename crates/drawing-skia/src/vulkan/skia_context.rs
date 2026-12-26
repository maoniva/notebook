use std::path::PathBuf;

use ash::vk::Handle;
use skia_safe::gpu::vk as skia_vk;
use skia_safe::gpu::{
    self, ContextOptions, DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts,
};
use skia_safe::{ColorType, Surface};

use super::backend_context::with_backend_context;
use super::device::VulkanDevice;
use super::kept_pipelines::{
    KeptPipelines, ProgramsBuiltFromMemory, ProgramsInMemory, ProgramsInMemoryBound, StoredProgram,
};
use super::swapchain::AcquiredImage;

/// Skia's Ganesh context, with the pipelines it keeps between launches when it keeps them, which it is dropped
/// before. Every Skia object made on it here is a surface that lives for one frame or a kept image of the renderer's,
/// which belongs to the context and to no swapchain. Both are dropped inside this crate, the kept images as the
/// renderer lets go of them or, by the order of its fields, before this, so nothing holds the context once this is
/// dropped.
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

    /// Why each pipeline Skia compiled since the last call could not be written to the folder they are kept in.
    pub fn take_pipelines_not_kept(&self) -> Vec<String> {
        self.kept_pipelines
            .as_ref()
            .map_or_else(Vec::new, |kept| kept.take_not_written())
    }

    /// How many kept pipelines were read from the folder they are kept in, in place of compiling them.
    pub fn kept_pipelines_read(&self) -> usize {
        self.kept_pipelines.as_ref().map_or(0, |kept| kept.read())
    }

    /// The programs kept in memory for the session, while they are kept there.
    pub fn programs_in_memory(&self) -> ProgramsInMemory {
        self.kept_pipelines
            .as_ref()
            .map_or_else(ProgramsInMemory::default, |kept| kept.programs_in_memory())
    }

    /// The programs built from memory since this was last asked, when any were built or kept since.
    pub fn take_programs_built_from_memory(&self) -> Option<ProgramsBuiltFromMemory> {
        self.kept_pipelines.as_ref()?.take_built_from_memory()
    }

    /// Whether the programs Ganesh compiles are named, which they are while pipelines are kept in a folder or
    /// named.
    pub fn names_programs(&self) -> bool {
        self.kept_pipelines
            .as_ref()
            .is_some_and(|kept| kept.names())
    }

    /// The programs Ganesh compiled since this was last asked, while pipelines are kept or named, and none otherwise.
    pub fn take_compiled_programs(&self) -> Vec<StoredProgram> {
        self.kept_pipelines
            .as_ref()
            .map_or_else(Vec::new, |kept| kept.take_compiled())
    }
}

/// Skia's Ganesh context on the device's instance, device and queue, which keeps its pipelines in `pipeline_folder`
/// when it is given, names the programs it compiles when it keeps them or `names_programs` asks, and keeps each it
/// compiles in memory for the session within `programs_in_memory` when it is given, on a target where they can be
/// kept.
///
/// # Errors
///
/// Returns what failed when Skia refuses the device.
pub fn graphics_card_context(
    device: &VulkanDevice,
    pipeline_folder: Option<PathBuf>,
    names_programs: bool,
    programs_in_memory: Option<ProgramsInMemoryBound>,
) -> Result<GaneshContext, String> {
    let mut options = ContextOptions::new();
    let kept_pipelines = match pipeline_folder {
        Some(folder) => KeptPipelines::in_folder(folder),
        None if names_programs || programs_in_memory.is_some() => KeptPipelines::nowhere(),
        None => None,
    };
    let kept_pipelines =
        kept_pipelines.map(|kept| if names_programs { kept.naming() } else { kept });
    let mut kept_pipelines = match programs_in_memory {
        Some(bound) => kept_pipelines.map(|kept| kept.keeping_in_memory(bound)),
        None => kept_pipelines,
    };
    if let Some(kept_pipelines) = &mut kept_pipelines {
        // SAFETY: the context is made into a `GaneshContext` beside them, which drops it first.
        unsafe { kept_pipelines.hand_to(&mut options) };
    }
    let context = with_backend_context(device, |backend| {
        direct_contexts::make_vulkan(backend, &options)
    })
    .ok_or_else(|| "Skia made no context on the device".to_owned())?;
    Ok(GaneshContext {
        context,
        kept_pipelines,
        pipelines_written_when_last_kept: 0,
    })
}

/// The colour type Skia draws an image of `format` in, for the formats Skia draws a swapchain's images in.
pub const fn color_type_of(format: ash::vk::Format) -> Option<ColorType> {
    match format {
        ash::vk::Format::B8G8R8A8_UNORM => Some(ColorType::BGRA8888),
        ash::vk::Format::R8G8B8A8_UNORM => Some(ColorType::RGBA8888),
        _ => None,
    }
}

/// A Skia surface whose pixels are the swapchain's image `acquired`, which the caller presents once Skia has drawn
/// and flushed it.
pub fn surface_of_swapchain_image(
    context: &mut DirectContext,
    acquired: &AcquiredImage,
) -> Option<Surface> {
    let color_type = color_type_of(acquired.format)?;
    let format = match color_type {
        ColorType::BGRA8888 => skia_vk::Format::B8G8R8A8_UNORM,
        _ => skia_vk::Format::R8G8B8A8_UNORM,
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
