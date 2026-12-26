mod backend_context;
mod device;
#[cfg(feature = "graphite-vulkan")]
mod graphite_context;
#[cfg(feature = "vulkan")]
mod kept_pipelines;
#[cfg(feature = "vulkan")]
mod skia_context;
#[cfg(feature = "vulkan")]
mod swapchain;
#[cfg(feature = "vulkan")]
mod swapchain_failure;
#[cfg(feature = "vulkan")]
mod window_surface;

#[cfg(feature = "vulkan")]
pub use device::Card;
pub use device::{CardChoice, VulkanDevice};
#[cfg(feature = "graphite-vulkan")]
pub use graphite_context::graphite_context;
#[cfg(feature = "vulkan")]
pub use kept_pipelines::{
    ProgramsBuiltFromMemory, ProgramsInMemory, ProgramsInMemoryBound, ProgramsKeptInMemory,
    StoredProgram,
};
#[cfg(feature = "vulkan")]
pub use skia_context::{
    GaneshContext, color_type_of, flush_for_presenting, graphics_card_context,
    surface_of_swapchain_image,
};
#[cfg(feature = "vulkan")]
pub use swapchain::{AcquiredImage, Swapchain, SwapchainSettings};
#[cfg(feature = "vulkan")]
pub use swapchain_failure::{NotMadeAgain, SwapchainFailure};
#[cfg(feature = "vulkan")]
pub use window_surface::{PresentedOn, WindowHandles};
