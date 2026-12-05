use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{GraphicsCardRenderer, GraphicsCardUnavailable, unavailable};
use crate::typefaces::Typefaces;
use crate::vulkan::{CardChoice, VulkanDevice, graphics_card_context};

/// How long making the graphics card ready took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Loading Vulkan and making the instance and the device, on a thread of their own.
    pub device: Duration,
    /// Making Skia's context on the device, which compiles no pipeline yet.
    pub context: Duration,
}

/// The graphics card being made ready on a thread of its own: Vulkan's instance and device, which Skia's context is
/// made on once [`RendererPreparation::finish`] is called.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<(VulkanDevice, Duration), String>>,
    pipeline_folder: Option<PathBuf>,
    names_programs: bool,
    programs_in_memory: bool,
}

impl RendererPreparation {
    /// Starts making the device that `choice` picks ready. Pipelines are kept between launches in `pipeline_folder`
    /// when it is given: read from it when Skia would compile them, and written to it as Skia compiles them and
    /// with [`GraphicsCardRenderer::keep_pipelines`].
    #[must_use]
    pub fn start(choice: CardChoice, pipeline_folder: Option<PathBuf>) -> Self {
        Self {
            thread: std::thread::spawn(move || {
                let started = Instant::now();
                VulkanDevice::new(choice).map(|device| (device, started.elapsed()))
            }),
            pipeline_folder,
            names_programs: false,
            programs_in_memory: false,
        }
    }

    /// The same preparation, whose renderer names each program Skia compiles
    /// ([`GraphicsCardRenderer::take_compiled_programs`]) even where it keeps no pipelines, for a check of what a
    /// warm-up leaves to compile. It costs a description of each program, so a program that ships does not ask it.
    #[must_use]
    pub const fn naming_compiled_programs(mut self) -> Self {
        self.names_programs = true;
        self
    }

    /// The same preparation, whose renderer keeps each program Skia compiles in memory for the session, so that a
    /// program Skia builds again for another clip, batch or render pass skips compiling its shaders
    /// ([`GraphicsCardRenderer::programs_in_memory`]). It is part of the warm-up, which leaves those builds to later
    /// frames, and costs the memory of the programs, on x86-64.
    #[must_use]
    pub const fn keeping_programs_in_memory(mut self) -> Self {
        self.programs_in_memory = true;
        self
    }

    /// Waits for the device, and makes Skia's context on it.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Vulkan offers no device of the choice, or Vulkan or Skia refused it.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        let (device, device_time) = self
            .thread
            .join()
            .unwrap_or_else(|_| Err("making the graphics card ready panicked".to_owned()))
            .map_err(unavailable)?;
        let started = Instant::now();
        let context = graphics_card_context(
            &device,
            self.pipeline_folder,
            self.names_programs,
            self.programs_in_memory,
        )
        .map_err(unavailable)?;
        Ok(GraphicsCardRenderer {
            context,
            typefaces: Typefaces::default(),
            preparation_times: PreparationTimes {
                device: device_time,
                context: started.elapsed(),
            },
            device: Arc::new(device),
        })
    }
}
