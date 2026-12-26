use ash::vk;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use super::device::VulkanDevice;

/// A window of the platform's window system, whose handles a Vulkan surface is made from: X11's, through Xlib or
/// XCB, or a Wayland compositor's.
pub trait WindowHandles: HasWindowHandle + HasDisplayHandle + Send + Sync {}

impl<T: HasWindowHandle + HasDisplayHandle + Send + Sync> WindowHandles for T {}

/// What a swapchain presents its frames on.
pub enum PresentedOn {
    /// A window, which it keeps alive.
    Window(Box<dyn WindowHandles>),
    /// Nothing: Vulkan's headless surface, whose size is the one asked for.
    NoWindow,
}

/// Makes a Vulkan surface of what a swapchain is `presented_on`, on the device's instance.
///
/// # Errors
///
/// Returns what failed when Vulkan offers no such surface or refuses it.
pub fn make_surface_of(
    device: &VulkanDevice,
    presented_on: &PresentedOn,
) -> Result<vk::SurfaceKHR, String> {
    match presented_on {
        PresentedOn::Window(window) => make_window_surface(device, &**window),
        PresentedOn::NoWindow => make_headless_surface(device),
    }
}

fn make_headless_surface(device: &VulkanDevice) -> Result<vk::SurfaceKHR, String> {
    if !device.offers_window_surface(ash::ext::headless_surface::NAME) {
        return Err("Vulkan offers no surface without a window".to_owned());
    }
    // SAFETY: the instance is alive and was made with the extension, and the surface refers to nothing else.
    unsafe {
        ash::ext::headless_surface::Instance::new(device.entry(), device.instance())
            .create_headless_surface(&vk::HeadlessSurfaceCreateInfoEXT::default(), None)
    }
    .map_err(|error| format!("Vulkan made no surface without a window: {error}"))
}

/// Makes a Vulkan surface of `window` on the device's instance.
///
/// # Errors
///
/// Returns what failed when the window's handles cannot be read, its window system is one Vulkan's instance
/// offers no surface for, or Vulkan refuses the surface.
fn make_window_surface(
    device: &VulkanDevice,
    window: &dyn WindowHandles,
) -> Result<vk::SurfaceKHR, String> {
    let display = window
        .display_handle()
        .map_err(|error| format!("the window has no display handle: {error}"))?
        .as_raw();
    let window = window
        .window_handle()
        .map_err(|error| format!("the window has no window handle: {error}"))?
        .as_raw();
    let (entry, instance) = (device.entry(), device.instance());
    let made = match (display, window) {
        (RawDisplayHandle::Xlib(display), RawWindowHandle::Xlib(window))
            if device.offers_window_surface(ash::khr::xlib_surface::NAME) =>
        {
            let display = display
                .display
                .ok_or("the X11 window has no display connection")?;
            let create_info = vk::XlibSurfaceCreateInfoKHR::default()
                .dpy(display.as_ptr().cast())
                .window(window.window);
            // SAFETY: the display connection and the window are the live window's, which the surface's owner keeps
            // alive for as long as the surface.
            unsafe {
                ash::khr::xlib_surface::Instance::new(entry, instance)
                    .create_xlib_surface(&create_info, None)
            }
        }
        (RawDisplayHandle::Xcb(display), RawWindowHandle::Xcb(window))
            if device.offers_window_surface(ash::khr::xcb_surface::NAME) =>
        {
            let connection = display
                .connection
                .ok_or("the X11 window has no XCB connection")?;
            let create_info = vk::XcbSurfaceCreateInfoKHR::default()
                .connection(connection.as_ptr())
                .window(window.window.get());
            // SAFETY: the connection and the window are the live window's, which the surface's owner keeps alive
            // for as long as the surface.
            unsafe {
                ash::khr::xcb_surface::Instance::new(entry, instance)
                    .create_xcb_surface(&create_info, None)
            }
        }
        (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(window))
            if device.offers_window_surface(ash::khr::wayland_surface::NAME) =>
        {
            let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
                .display(display.display.as_ptr())
                .surface(window.surface.as_ptr());
            // SAFETY: the display and the surface are the live window's, which the surface's owner keeps alive for
            // as long as the Vulkan surface.
            unsafe {
                ash::khr::wayland_surface::Instance::new(entry, instance)
                    .create_wayland_surface(&create_info, None)
            }
        }
        (display, _) => {
            return Err(format!(
                "Vulkan offers no surface for this window system: {display:?}"
            ));
        }
    };
    made.map_err(|error| format!("Vulkan made no surface of the window: {error}"))
}
