use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use skia_safe::gpu::{self, Budgeted, DirectContext, SurfaceOrigin};
use skia_safe::{AlphaType, Color, ImageInfo};

use crate::display_list_drawing::KeptForDrawing;
use crate::display_list_drawing::draw_display_list;
use crate::vulkan::{StoredProgram, color_type_of};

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
/// images, at their size, whole and again cut by a clip on whole pixels, since Ganesh compiles a draw such a clip cuts
/// apart from the same draw whole, then the whole list again moved by a group, since Ganesh compiles a draw on a moved
/// canvas apart from the same draw on one that is not, as a circle inside a rounded clip, and then one item of each kind
/// alone, each flushed apart, since Ganesh compiles a draw batched with others apart from the same draw alone, and flushes it without presenting or waiting for the graphics card, so that Ganesh
/// compiles the pipelines a frame on that swapchain needs. Without this module the renderers warm up with
/// `FrameRenderer`'s default, which does nothing.
///
/// # Errors
///
/// Returns what failed when the format is not one Skia draws a swapchain in, Skia made no texture, or Skia could not
/// flush it.
pub fn warm_up_like_swapchain(
    context: &mut DirectContext,
    kept_for_drawing: &mut KeptForDrawing,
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
    let drawn_whole_and_cut =
        super::drawn_whole_and_cut_by_a_scissor(frame.display_list, size, frame.scale);
    draw_display_list(canvas, kept_for_drawing, &drawn_whole_and_cut, frame.scale);
    flush(context, &mut surface)?;
    for alone in super::drawn_apart(frame.display_list, frame.scale) {
        draw_display_list(surface.canvas(), kept_for_drawing, &alone, frame.scale);
        flush(context, &mut surface)?;
    }
    Ok(())
}

fn flush(context: &mut DirectContext, surface: &mut skia_safe::Surface) -> Result<(), String> {
    context
        .flush_and_submit_surface(surface, None)
        .map(|_submitted| ())
        .map_err(|failed| format!("Skia could not flush the warm-up: {failed:?}"))
}

const PART_KINDS: [&str; 3] = ["geomProcClassID", "fpClassID", "xpClassID"];
const NOT_A_PROGRAM: &str = "VkPipelineCache";

/// A program Ganesh compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledProgram {
    /// The parts its description lists, such as `QuadPerEdgeAAGeometryProcessor + CircularRRect + Porter Duff`.
    pub name: String,
    /// A hash of the key Ganesh stores it under, which it gives every program built from the same shaders, whatever
    /// the clip, batch or render pass it is built for, so that a program built again for another of these keeps it.
    pub key: u64,
}

/// Each program of `stored` but Vulkan's pipeline cache, named by the parts its description lists, leaving out empty
/// parts.
pub fn compiled_programs(stored: Vec<StoredProgram>) -> Vec<CompiledProgram> {
    stored
        .into_iter()
        .filter(|program| program.description.trim() != NOT_A_PROGRAM)
        .map(|program| {
            let lines: Vec<&str> = program.description.lines().collect();
            let name = lines
                .windows(2)
                .filter(|pair| {
                    pair[0] != "Null" && PART_KINDS.iter().any(|kind| pair[1].starts_with(kind))
                })
                .map(|pair| pair[0])
                .collect::<Vec<_>>()
                .join(" + ");
            CompiledProgram {
                name,
                key: program.key,
            }
        })
        .collect()
}
