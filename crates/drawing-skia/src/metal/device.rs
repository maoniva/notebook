use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice};

/// The system's Metal device and a command queue of its own, from which either engine makes its context.
pub struct MetalDevice {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    command_queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
}

impl MetalDevice {
    /// The system's default Metal device and a new command queue on it.
    ///
    /// # Errors
    ///
    /// Returns what failed when Metal has no device or the device makes no command queue.
    pub fn new() -> Result<Self, String> {
        let device = MTLCreateSystemDefaultDevice().ok_or("Metal has no device")?;
        let command_queue = device
            .newCommandQueue()
            .ok_or("the Metal device made no command queue")?;
        Ok(Self {
            device,
            command_queue,
        })
    }

    /// The Metal device.
    #[cfg(feature = "metal")]
    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        &self.device
    }

    /// The command queue each frame's commands go to.
    #[cfg(feature = "metal")]
    pub fn command_queue(&self) -> &ProtocolObject<dyn MTLCommandQueue> {
        &self.command_queue
    }

    /// The device's name, as Metal gives it.
    pub fn name(&self) -> String {
        self.device.name().to_string()
    }

    /// Skia's Ganesh context on the device and its queue.
    ///
    /// # Errors
    ///
    /// Returns what failed when Skia refuses the device.
    #[cfg(feature = "metal")]
    pub fn ganesh_context(&self) -> Result<skia_safe::gpu::DirectContext, String> {
        use skia_safe::gpu::{direct_contexts, mtl};
        // SAFETY: both pointers are to live Metal objects, which Skia's backend context retains while it lives.
        let backend = unsafe {
            mtl::BackendContext::new(
                Retained::as_ptr(&self.device).cast(),
                Retained::as_ptr(&self.command_queue).cast(),
            )
        };
        direct_contexts::make_metal(&backend, None)
            .ok_or_else(|| "Skia made no Ganesh context for the Metal device".to_owned())
    }

    /// Skia's Graphite context on the device and its queue.
    ///
    /// # Errors
    ///
    /// Returns what failed when Skia refuses the device.
    #[cfg(feature = "graphite-metal")]
    pub fn graphite_context(&self) -> Result<skia_safe::gpu::graphite::Context, String> {
        use skia_safe::gpu::graphite::mtl::{BackendContext, context_factory};
        // SAFETY: both pointers are to live Metal objects, which Skia's backend context retains while it lives.
        let backend = unsafe {
            BackendContext::new(
                Retained::as_ptr(&self.device).cast_mut().cast(),
                Retained::as_ptr(&self.command_queue).cast_mut().cast(),
            )
        };
        context_factory::make_metal(&backend, None)
            .ok_or_else(|| "Skia made no Graphite context for the Metal device".to_owned())
    }
}
