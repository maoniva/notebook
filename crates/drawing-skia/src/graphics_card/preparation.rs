use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{GraphicsCardRenderer, GraphicsCardUnavailable, unavailable};
use crate::display_list_drawing::KeptForDrawing;
use crate::vulkan::{CardChoice, ProgramsInMemoryBound, VulkanDevice, graphics_card_context};

/// How long making the graphics card ready took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Loading Vulkan and making the instance and the device, on a thread of their own.
    pub device: Duration,
    /// Making Skia's context on the device, which compiles no pipeline yet.
    pub context: Duration,
}

/// What a renderer is prepared with besides its device and its pipeline folder.
///
/// Whether it names the programs Skia compiles and keeps them in memory, so that a renderer made again, such as on
/// the software driver after the graphics card failed, is prepared alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RendererSettings {
    names_programs: bool,
    programs_in_memory: Option<ProgramsInMemoryBound>,
}

impl RendererSettings {
    /// Starts making the device that `choice` picks ready, as [`RendererPreparation::start`] does, prepared with
    /// these settings.
    #[must_use]
    pub fn start(
        self,
        choice: CardChoice,
        pipeline_folder: Option<PathBuf>,
    ) -> RendererPreparation {
        RendererPreparation {
            settings: self,
            ..RendererPreparation::start(choice, pipeline_folder)
        }
    }
}

type DeviceOrRefusal = Result<(VulkanDevice, Duration), String>;

#[derive(Debug)]
struct DeviceThread(Option<JoinHandle<DeviceOrRefusal>>);

impl DeviceThread {
    fn start(choice: CardChoice) -> Self {
        Self(Some(std::thread::spawn(move || {
            let started = Instant::now();
            VulkanDevice::new(choice).map(|device| (device, started.elapsed()))
        })))
    }

    fn finish(mut self) -> DeviceOrRefusal {
        self.join()
            .unwrap_or_else(|| Err("making the graphics card ready panicked".to_owned()))
    }

    fn join(&mut self) -> Option<DeviceOrRefusal> {
        self.0.take()?.join().ok()
    }
}

impl Drop for DeviceThread {
    fn drop(&mut self) {
        let _unused_device = self.join();
    }
}

/// The graphics card being made ready on a thread of its own: Vulkan's instance and device, which Skia's context is
/// made on once [`RendererPreparation::finish`] is called.
///
/// Dropped unfinished, such as where the window cannot be opened, it waits for that thread to end: a program that
/// exits while the thread still loads a driver can crash, since its exit handlers then run beside the loading.
#[derive(Debug)]
pub struct RendererPreparation {
    device_thread: DeviceThread,
    pipeline_folder: Option<PathBuf>,
    settings: RendererSettings,
}

impl RendererPreparation {
    /// Starts making the device that `choice` picks ready. Pipelines are kept between launches in `pipeline_folder`
    /// when it is given: read from it when Skia would compile them, and written to it as Skia compiles them and
    /// with [`GraphicsCardRenderer::keep_pipelines`].
    #[must_use]
    pub fn start(choice: CardChoice, pipeline_folder: Option<PathBuf>) -> Self {
        Self {
            device_thread: DeviceThread::start(choice),
            pipeline_folder,
            settings: RendererSettings::default(),
        }
    }

    /// The same preparation, whose renderer names each program Skia compiles
    /// ([`GraphicsCardRenderer::take_compiled_programs`]) even where it keeps no pipelines, for a check of what a
    /// warm-up leaves to compile. It costs a copy of each program's description, which Ganesh makes anyway whenever
    /// the renderer keeps pipelines in a folder or in memory, so a program that ships does not ask it.
    #[must_use]
    pub const fn naming_compiled_programs(mut self) -> Self {
        self.settings.names_programs = true;
        self
    }

    /// The same preparation, whose renderer is warmed up: it keeps each program Skia compiles in memory for the
    /// session, within [`ProgramsInMemoryBound::FOR_WARM_UP`], since Skia builds a program again for each clip, batch
    /// and render pass it is drawn under, which a warm-up cannot all foresee. A build again then skips compiling the
    /// program's shaders ([`GraphicsCardRenderer::programs_in_memory`]). On x86-64 alone.
    #[must_use]
    pub const fn for_warm_up(self) -> Self {
        self.keeping_programs_in_memory_within(ProgramsInMemoryBound::FOR_WARM_UP)
    }

    /// The same preparation, whose renderer keeps each program Skia compiles in memory within `bound`, as
    /// [`Self::for_warm_up`] does within its own.
    #[must_use]
    pub const fn keeping_programs_in_memory_within(mut self, bound: ProgramsInMemoryBound) -> Self {
        self.settings.programs_in_memory = Some(bound);
        self
    }

    /// What the renderer is prepared with besides its device and its pipeline folder.
    #[must_use]
    pub const fn settings(&self) -> RendererSettings {
        self.settings
    }

    /// Waits for the device, and makes Skia's context on it.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when Vulkan offers no device of the choice, or Vulkan or Skia refused it.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        let (device, device_time) = self.device_thread.finish().map_err(unavailable)?;
        let started = Instant::now();
        let context = graphics_card_context(
            &device,
            self.pipeline_folder,
            self.settings.names_programs,
            self.settings.programs_in_memory,
        )
        .map_err(unavailable)?;
        Ok(GraphicsCardRenderer {
            context,
            kept_for_drawing: KeptForDrawing::default(),
            preparation_times: PreparationTimes {
                device: device_time,
                context: started.elapsed(),
            },
            device: Arc::new(device),
            settings: self.settings,
        })
    }
}
