use skia_safe::gpu::graphite::{Context, vk::context_factory};

use super::backend_context::with_backend_context;
use super::device::VulkanDevice;

/// Skia's Graphite context on the device's instance, device and queue, for the Graphite comparison off the screen.
///
/// # Errors
///
/// Returns what failed when Skia refuses the device.
pub fn graphite_context(device: &VulkanDevice) -> Result<Context, String> {
    with_backend_context(device, |backend| {
        context_factory::make_vulkan(backend, None)
    })
    .ok_or_else(|| "Skia made no Graphite context on the device".to_owned())
}
