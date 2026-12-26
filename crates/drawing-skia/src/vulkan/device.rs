use std::ffi::{CStr, c_char};

use ash::{Device, Entry, Instance, vk};

/// Which Vulkan device draws: a graphics card, or the software driver, which draws on the processor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardChoice {
    /// The fastest graphics card Vulkan offers: one of its own before one built into the processor's package,
    /// never the software driver.
    GraphicsCard,
    /// The software driver, found by its device type, for where no graphics card can present.
    SoftwareDriver,
}

/// The device that draws, as its driver names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// The device's name, such as "Intel(R) Graphics (RPL-P)" or "llvmpipe (LLVM 19.1.7, 256 bits)".
    pub name: String,
    /// The driver's name and version, such as "Intel open-source Mesa driver Mesa 25.0.7".
    pub driver: String,
    /// Whether it is the software driver, which draws on the processor.
    pub is_software_driver: bool,
}

const LOWEST_API_VERSION: u32 = vk::API_VERSION_1_1;
const HIGHEST_API_VERSION: u32 = vk::API_VERSION_1_3;
const WINDOW_SURFACE_EXTENSIONS: [&CStr; 4] = [
    ash::khr::xlib_surface::NAME,
    ash::khr::xcb_surface::NAME,
    ash::khr::wayland_surface::NAME,
    ash::ext::headless_surface::NAME,
];

/// A Vulkan instance and one device on it, with the one queue that draws and presents, destroyed when dropped.
pub struct VulkanDevice {
    entry: Entry,
    instance: Instance,
    physical_device: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    queue_family: u32,
    api_version: u32,
    #[cfg(feature = "vulkan")]
    window_surface_extensions: Vec<&'static CStr>,
    card: Card,
}

impl std::fmt::Debug for VulkanDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VulkanDevice")
            .field("card", &self.card)
            .finish_non_exhaustive()
    }
}

impl VulkanDevice {
    /// Loads Vulkan, makes an instance with every window system's surface it offers and the one of no window, and a device on the card
    /// `choice` picks.
    ///
    /// # Errors
    ///
    /// Returns what failed when Vulkan cannot be loaded, or no device of the choice can draw.
    pub fn new(choice: CardChoice) -> Result<Self, String> {
        // SAFETY: loading the Vulkan loader runs its library's initialisers, which only set up its own state.
        let entry =
            unsafe { Entry::load() }.map_err(|error| format!("no Vulkan loader: {error}"))?;
        let MadeInstance {
            instance,
            #[cfg(feature = "vulkan")]
            window_surface_extensions,
            api_version,
        } = make_instance(&entry)?;
        match open_device(&instance, api_version, choice) {
            Ok(opened) => Ok(Self {
                entry,
                instance,
                physical_device: opened.physical_device,
                device: opened.device,
                queue: opened.queue,
                queue_family: opened.queue_family,
                api_version: opened.api_version,
                #[cfg(feature = "vulkan")]
                window_surface_extensions,
                card: opened.card,
            }),
            Err(reason) => {
                // SAFETY: the instance was made above and nothing made from it is left.
                unsafe { instance.destroy_instance(None) };
                Err(reason)
            }
        }
    }

    pub const fn card(&self) -> &Card {
        &self.card
    }

    pub const fn entry(&self) -> &Entry {
        &self.entry
    }

    pub const fn instance(&self) -> &Instance {
        &self.instance
    }

    pub const fn physical_device(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    pub const fn device(&self) -> &Device {
        &self.device
    }

    pub const fn queue(&self) -> vk::Queue {
        self.queue
    }

    pub const fn queue_family(&self) -> u32 {
        self.queue_family
    }

    /// The Vulkan version both the instance and the device were made for, the lower of the two.
    pub const fn api_version(&self) -> u32 {
        self.api_version
    }

    #[cfg(feature = "vulkan")]
    pub fn offers_window_surface(&self, extension: &CStr) -> bool {
        self.window_surface_extensions.contains(&extension)
    }

    /// Waits until the device has finished all the work given to it.
    ///
    /// # Errors
    ///
    /// Returns Vulkan's result when the wait failed, such as `ERROR_DEVICE_LOST`: a lost device runs nothing more.
    pub fn wait_until_idle(&self) -> Result<(), vk::Result> {
        // SAFETY: the device is alive while `self` is, and no other thread submits to its queue.
        unsafe { self.device.device_wait_idle() }
    }
}

impl Drop for VulkanDevice {
    fn drop(&mut self) {
        let _lost_device_runs_nothing_more = self.wait_until_idle();
        // SAFETY: the device is idle, or lost, when it runs nothing more. Every object made from the device and the instance is gone: each swapchain holds the device behind
        // an `Arc`, and Skia's context is dropped before the device, as the renderer's fields put the context before
        // its `Arc` of the device.
        unsafe {
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

struct MadeInstance {
    instance: Instance,
    #[cfg(feature = "vulkan")]
    window_surface_extensions: Vec<&'static CStr>,
    api_version: u32,
}

fn make_instance(entry: &Entry) -> Result<MadeInstance, String> {
    // SAFETY: the entry is loaded, and the call only reads the loader's list.
    let offered = unsafe { entry.enumerate_instance_extension_properties(None) }
        .map_err(|error| format!("Vulkan lists no instance extensions: {error}"))?;
    let offers = |name: &CStr| {
        offered
            .iter()
            .any(|extension| extension.extension_name_as_c_str() == Ok(name))
    };
    if !offers(ash::khr::surface::NAME) {
        return Err("Vulkan offers no surfaces".to_owned());
    }
    let window_surface_extensions: Vec<&'static CStr> = WINDOW_SURFACE_EXTENSIONS
        .into_iter()
        .filter(|name| offers(name))
        .collect();
    let enabled: Vec<*const c_char> = std::iter::once(ash::khr::surface::NAME)
        .chain(window_surface_extensions.iter().copied())
        .map(CStr::as_ptr)
        .collect();
    // SAFETY: the entry is loaded, and the call only reads the loader's version.
    let loader_version = unsafe { entry.try_enumerate_instance_version() }
        .ok()
        .flatten()
        .unwrap_or(vk::API_VERSION_1_0);
    if loader_version < LOWEST_API_VERSION {
        return Err("the Vulkan loader is older than Vulkan 1.1".to_owned());
    }
    let api_version = loader_version.min(HIGHEST_API_VERSION);
    let application = vk::ApplicationInfo::default()
        .application_name(c"Notebook")
        .api_version(api_version);
    let create_info = vk::InstanceCreateInfo::default()
        .application_info(&application)
        .enabled_extension_names(&enabled);
    // SAFETY: the create info and the names it points to live until the call returns.
    let instance = unsafe { entry.create_instance(&create_info, None) }
        .map_err(|error| format!("Vulkan made no instance: {error}"))?;
    Ok(MadeInstance {
        instance,
        #[cfg(feature = "vulkan")]
        window_surface_extensions,
        api_version,
    })
}

struct OpenedDevice {
    physical_device: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    queue_family: u32,
    api_version: u32,
    card: Card,
}

struct Candidate {
    physical_device: vk::PhysicalDevice,
    queue_family: u32,
    properties: vk::PhysicalDeviceProperties,
}

fn open_device(
    instance: &Instance,
    instance_version: u32,
    choice: CardChoice,
) -> Result<OpenedDevice, String> {
    // SAFETY: the instance is alive, and the call only reads its list of devices.
    let physical_devices = unsafe { instance.enumerate_physical_devices() }
        .map_err(|error| format!("Vulkan lists no devices: {error}"))?;
    let candidate = physical_devices
        .into_iter()
        .filter_map(|physical_device| candidate(instance, physical_device))
        .filter_map(|candidate| {
            rank(candidate.properties.device_type, choice).map(|rank| (rank, candidate))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, candidate)| candidate)
        .ok_or_else(|| match choice {
            CardChoice::GraphicsCard => "Vulkan offers no graphics card that can draw".to_owned(),
            CardChoice::SoftwareDriver => "Vulkan offers no software driver".to_owned(),
        })?;
    let priorities = [1.0];
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(candidate.queue_family)
        .queue_priorities(&priorities)];
    let extensions = [ash::khr::swapchain::NAME.as_ptr()];
    let create_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_extension_names(&extensions);
    // SAFETY: the physical device is the instance's, it offers the swapchain extension and the queue family, and
    // the create info lives until the call returns.
    let device = unsafe { instance.create_device(candidate.physical_device, &create_info, None) }
        .map_err(|error| format!("Vulkan made no device: {error}"))?;
    // SAFETY: the device was made with one queue of this family.
    let queue = unsafe { device.get_device_queue(candidate.queue_family, 0) };
    let api_version = candidate.properties.api_version.min(instance_version);
    let card = Card {
        name: text(candidate.properties.device_name_as_c_str().ok()),
        driver: driver_name(instance, &candidate, api_version),
        is_software_driver: candidate.properties.device_type == vk::PhysicalDeviceType::CPU,
    };
    Ok(OpenedDevice {
        physical_device: candidate.physical_device,
        device,
        queue,
        queue_family: candidate.queue_family,
        api_version,
        card,
    })
}

const fn rank(device_type: vk::PhysicalDeviceType, choice: CardChoice) -> Option<u8> {
    match (choice, device_type) {
        (CardChoice::SoftwareDriver, vk::PhysicalDeviceType::CPU)
        | (CardChoice::GraphicsCard, vk::PhysicalDeviceType::DISCRETE_GPU) => Some(0),
        (CardChoice::GraphicsCard, vk::PhysicalDeviceType::INTEGRATED_GPU) => Some(1),
        (CardChoice::GraphicsCard, vk::PhysicalDeviceType::VIRTUAL_GPU) => Some(2),
        (CardChoice::GraphicsCard, vk::PhysicalDeviceType::OTHER) => Some(3),
        _ => None,
    }
}

fn candidate(instance: &Instance, physical_device: vk::PhysicalDevice) -> Option<Candidate> {
    // SAFETY: the physical device is one the instance listed, and these calls only read about it.
    let (properties, families, extensions) = unsafe {
        (
            instance.get_physical_device_properties(physical_device),
            instance.get_physical_device_queue_family_properties(physical_device),
            instance
                .enumerate_device_extension_properties(physical_device)
                .ok()?,
        )
    };
    let offers_swapchain = extensions
        .iter()
        .any(|extension| extension.extension_name_as_c_str() == Ok(ash::khr::swapchain::NAME));
    let queue_family = families
        .iter()
        .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))?;
    if !offers_swapchain || properties.api_version < LOWEST_API_VERSION {
        return None;
    }
    Some(Candidate {
        physical_device,
        queue_family: u32::try_from(queue_family).ok()?,
        properties,
    })
}

fn driver_name(instance: &Instance, candidate: &Candidate, api_version: u32) -> String {
    if api_version < vk::API_VERSION_1_2 {
        return String::new();
    }
    let mut driver = vk::PhysicalDeviceDriverProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut driver);
    // SAFETY: the instance and the device were made for Vulkan 1.2 or later, whose driver properties may be chained, and both structures live until
    // the call returns.
    unsafe { instance.get_physical_device_properties2(candidate.physical_device, &mut properties) };
    let (driver_name, driver_info) = (
        text(driver.driver_name_as_c_str().ok()),
        text(driver.driver_info_as_c_str().ok()),
    );
    format!("{driver_name} {driver_info}").trim().to_owned()
}

fn text(name: Option<&CStr>) -> String {
    name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}
