use std::ffi::c_void;

use ash::vk::Handle;
use skia_safe::gpu::vk::{self as skia_vk, GetProcOf};

use super::device::VulkanDevice;

/// Calls `make_context` with Skia's description of the device, its instance and its one queue, from which either
/// engine makes its context, and gives back what it returns. The description lives only for the call, since it
/// borrows how Skia finds Vulkan's functions, which an engine reads while it makes its context.
pub fn with_backend_context<T>(
    device: &VulkanDevice,
    make_context: impl FnOnce(&skia_vk::BackendContext<'_>) -> T,
) -> T {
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
    // SAFETY: the instance, physical device, device and queue are the device's, which outlives every context made
    // from this description: each holder of an engine's context keeps the device and drops the context first, either
    // behind an `Arc` dropped after it or as a field declared after it. No device features are given.
    let backend = unsafe { builder.build() };
    make_context(&backend)
}
