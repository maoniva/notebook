#[cfg(feature = "metal")]
mod metal;
#[cfg(feature = "vulkan")]
mod vulkan;

#[cfg(feature = "metal")]
pub use metal::warm_up_like_texture;
#[cfg(feature = "vulkan")]
pub use vulkan::{SwapchainFrame, program_names, warm_up_like_swapchain};
