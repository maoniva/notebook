#[cfg(feature = "metal")]
mod metal;
#[cfg(feature = "vulkan")]
mod vulkan;

#[cfg(feature = "metal")]
pub use metal::warm_up_like_texture;
#[cfg(feature = "vulkan")]
pub use vulkan::{SwapchainFrame, warm_up_like_swapchain};

const PART_KINDS: [&str; 3] = ["geomProcClassID", "fpClassID", "xpClassID"];
const NOT_A_PROGRAM: &str = "VkPipelineCache";

/// Each program of `descriptions`, as Ganesh describes a program it compiled, named by the parts its description
/// lists, such as `BitmapText + Blend + Rect + Porter Duff`, leaving out Vulkan's pipeline cache and empty parts.
#[cfg(feature = "vulkan")]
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
