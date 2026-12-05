use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use skia_safe::gpu::{self, Budgeted, DirectContext, SurfaceOrigin};
use skia_safe::{AlphaType, Color, ImageInfo};

use crate::display_list_drawing::draw_display_list;
use crate::typefaces::Typefaces;
use crate::vulkan::color_type_of;

/// A display list to warm up with, and the swapchain whose frames it warms up for.
pub struct SwapchainFrame<'a> {
    /// What to draw.
    pub display_list: &'a DisplayList,
    /// The device pixels to a pixel of the display list.
    pub scale: Scale,
    /// The format of the swapchain's images.
    pub format: ash::vk::Format,
    /// The size of the swapchain's images.
    pub size: FrameSize,
}

/// Warms Ganesh up for a swapchain's frames, so that the window's own surface is not needed: draws `frame`'s
/// display list into a texture of the colour type, alpha type, colour space and sample count of the swapchain's
/// images, at their size, and flushes it without presenting or waiting for the graphics card, so that Ganesh
/// compiles the pipelines a frame on that swapchain needs. Without this module the renderers warm up with
/// `FrameRenderer`'s default, which does nothing.
///
/// # Errors
///
/// Returns what failed when the format is not one Skia draws a swapchain in, Skia made no texture, or Skia could not
/// flush it.
pub fn warm_up_like_swapchain(
    context: &mut DirectContext,
    typefaces: &mut Typefaces,
    frame: &SwapchainFrame<'_>,
) -> Result<(), String> {
    let (format, size) = (frame.format, frame.size);
    let color_type = color_type_of(format)
        .ok_or_else(|| format!("Skia draws no swapchain of the format {format:?}"))?;
    let info = ImageInfo::new(
        (i32::from(size.width), i32::from(size.height)),
        color_type,
        AlphaType::Premul,
        None,
    );
    let mut surface = gpu::surfaces::render_target(
        context,
        Budgeted::Yes,
        &info,
        None,
        SurfaceOrigin::TopLeft,
        None,
        false,
        None,
    )
    .ok_or_else(|| "Skia made no texture to warm up in".to_owned())?;
    let canvas = surface.canvas();
    canvas.clear(Color::TRANSPARENT);
    draw_display_list(canvas, typefaces, frame.display_list, frame.scale);
    context
        .flush_and_submit_surface(&mut surface, None)
        .map(|_submitted| ())
        .map_err(|failed| format!("Skia could not flush the warm-up: {failed:?}"))
}

const PART_KINDS: [&str; 3] = ["geomProcClassID", "fpClassID", "xpClassID"];
const NOT_A_PROGRAM: &str = "VkPipelineCache";

/// Each program of `descriptions`, as Ganesh describes a program it compiled, named by the parts its description
/// lists, such as `BitmapText + Blend + Rect + Porter Duff`, leaving out Vulkan's pipeline cache and empty parts.
pub fn program_names(descriptions: Vec<String>) -> Vec<String> {
    descriptions
        .into_iter()
        .filter(|description| description.trim() != NOT_A_PROGRAM)
        .map(|description| {
            let lines: Vec<&str> = description.lines().collect();
            lines
                .windows(2)
                .filter(|pair| {
                    pair[0] != "Null" && PART_KINDS.iter().any(|kind| pair[1].starts_with(kind))
                })
                .map(|pair| pair[0])
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect()
}
