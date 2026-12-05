use skia_safe::gpu::Mipmapped;
use skia_safe::gpu::graphite::{self, Context, InsertRecordingInfo, InsertStatus, Recorder};
use skia_safe::{ImageInfo, Surface};

use crate::Image;

#[cfg(feature = "graphite-metal")]
use crate::metal::MetalDevice;
#[cfg(feature = "graphite-vulkan")]
use crate::vulkan::{CardChoice, VulkanDevice, graphite_context};

/// Skia's Graphite context and its one recorder, before the device they were made on, which they are dropped
/// before.
pub struct EngineContext {
    recorder: Recorder,
    context: Context,
    #[cfg(feature = "graphite-vulkan")]
    device: VulkanDevice,
    #[cfg(feature = "graphite-metal")]
    device: MetalDevice,
}

impl EngineContext {
    pub const NAME: &'static str = "Graphite";

    #[cfg(feature = "graphite-vulkan")]
    pub fn new(choice: CardChoice) -> Result<Self, String> {
        let device = VulkanDevice::new(choice)?;
        let mut context = graphite_context(&device)?;
        let recorder = context
            .make_recorder(None)
            .ok_or("Skia made no Graphite recorder")?;
        Ok(Self {
            recorder,
            context,
            device,
        })
    }

    #[cfg(feature = "graphite-metal")]
    pub fn new() -> Result<Self, String> {
        let device = MetalDevice::new()?;
        let mut context = device.graphite_context()?;
        let recorder = context
            .make_recorder(None)
            .ok_or("Skia made no Graphite recorder")?;
        Ok(Self {
            recorder,
            context,
            device,
        })
    }

    #[cfg(feature = "graphite-vulkan")]
    pub fn device_name(&self) -> String {
        self.device.card().name.clone()
    }

    #[cfg(feature = "graphite-metal")]
    pub fn device_name(&self) -> String {
        self.device.name()
    }

    pub fn surface(&mut self, info: &ImageInfo) -> Option<Surface> {
        graphite::surfaces::render_target(&mut self.recorder, info, Mipmapped::No, None, None)
    }

    /// Snaps what was drawn into a recording and inserts it into the context, which has not submitted it yet.
    pub fn record(&mut self, _surface: &mut Surface) -> Result<(), String> {
        let mut recording = self
            .recorder
            .snap()
            .ok_or("Skia's recorder gave no recording")?;
        match self
            .context
            .insert_recording(&InsertRecordingInfo::new(&mut recording))
        {
            InsertStatus::Success => Ok(()),
            status => Err(format!("Skia could not insert the recording: {status:?}")),
        }
    }

    pub fn submit_and_wait(&mut self) -> Result<(), String> {
        if self.context.submit_and_wait() {
            Ok(())
        } else {
            Err("Skia could not submit the frame".to_owned())
        }
    }

    pub fn read_pixels(
        &mut self,
        surface: &mut Surface,
        info: &ImageInfo,
        image: &mut Image,
    ) -> bool {
        let row_bytes = usize::from(image.width()) * 4;
        self.context.read_pixels(
            surface,
            info,
            image.premultiplied_rgba_mut(),
            row_bytes,
            (0, 0),
        )
    }
}
