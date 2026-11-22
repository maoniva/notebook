use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::driver::pipeline_cache::{OpenedPipelineCache, PipelineCacheFile};
use super::{
    FIRST_SIZE, GraphicsCardRenderer, GraphicsCardUnavailable, SURFACE_FORMAT, unavailable,
};
use crate::display_list_drawing::PreparedFonts;

/// How to make the graphics card ready.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreparationSettings {
    /// Draw with the software driver, which draws on the processor through the same graphics library, even where a
    /// graphics card could draw.
    pub software_driver: bool,
    /// The folder where compiled pipelines are kept between launches, one file for each adapter, so that a later
    /// launch need not compile its shaders again. Kept only where the graphics library can keep them, on Vulkan.
    pub pipeline_cache_folder: Option<PathBuf>,
}

/// The graphics card being made ready on a thread of its own: the device, and the renderer with its shaders
/// compiled, while the program does what it must before its first frame.
#[derive(Debug)]
pub struct RendererPreparation {
    thread: JoinHandle<Result<GraphicsCardRenderer, GraphicsCardUnavailable>>,
}

impl RendererPreparation {
    /// Starts making the graphics card ready, with no compiled pipelines kept between launches.
    #[must_use]
    pub fn start() -> Self {
        Self::start_with(PreparationSettings::default())
    }

    /// Starts making the graphics card ready, as `settings` say.
    #[must_use]
    pub fn start_with(settings: PreparationSettings) -> Self {
        Self {
            thread: std::thread::spawn(move || GraphicsCardRenderer::prepare(&settings)),
        }
    }

    /// Waits for the graphics card to be ready, and gives the renderer.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when no graphics card can draw.
    pub fn finish(self) -> Result<GraphicsCardRenderer, GraphicsCardUnavailable> {
        self.thread
            .join()
            .unwrap_or_else(|_| Err(unavailable("making the graphics card ready panicked")))
    }
}

/// How long making the graphics card ready took, on its own thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreparationTimes {
    /// Finding the graphics card and making a device of it.
    pub device: Duration,
    /// Making the renderer, which compiles its shaders, or finds them in the platform's cache or the kept
    /// pipelines.
    pub shaders: Duration,
}

/// The adapter a renderer draws with: a graphics card, or the software driver that stands in for one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// Its name, as its driver gives it.
    pub name: String,
    /// Its driver and the driver's version, as the driver gives them.
    pub driver: String,
    /// Whether it is a software driver, which draws on the processor.
    pub is_software_driver: bool,
}

/// What became of the pipelines kept between launches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptPipelines {
    /// None are kept: no folder was given, or the graphics library cannot keep them on this platform.
    NotKept,
    /// They were found, kept by an earlier launch, and handed to the driver; any the driver compiled beyond them
    /// were kept too.
    Found,
    /// None were found, and the ones compiled now were kept for the next launch.
    Written,
    /// They could not be kept for the next launch, for the reason given.
    NotWritten(String),
}

impl KeptPipelines {
    /// How the frame log names it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NotKept => "not_kept",
            Self::Found => "found",
            Self::Written => "written",
            Self::NotWritten(_) => "not_written",
        }
    }
}

impl GraphicsCardRenderer {
    fn prepare(settings: &PreparationSettings) -> Result<Self, GraphicsCardUnavailable> {
        let started = Instant::now();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: settings.software_driver,
            apply_limit_buckets: false,
        }))
        .map_err(unavailable)?;
        let cache_file = settings
            .pipeline_cache_folder
            .as_deref()
            .and_then(|folder| PipelineCacheFile::for_adapter(folder, &adapter));
        let (device, queue) = request_device(&adapter, cache_file.is_some())?;
        let device_made = Instant::now();
        let pipeline_cache = cache_file.map(|file| file.open(&device));
        let (renderer, resources) = vello_gpu::Renderer::new_with(
            &device,
            &queue,
            &vello_gpu::RenderTargetConfig {
                format: SURFACE_FORMAT,
                width: FIRST_SIZE.width,
                height: FIRST_SIZE.height,
            },
            pipeline_cache
                .as_ref()
                .map_or_else(vello_gpu::RenderSettings::default, |opened| {
                    vello_gpu::RenderSettings::default().with_pipeline_cache(opened.cache.clone())
                }),
        );
        let shaders_compiled = Instant::now();
        Ok(Self {
            adapter_description: describe(&adapter.get_info()),
            instance,
            adapter,
            device,
            queue,
            renderer,
            resources,
            scene: vello_gpu::Scene::new(FIRST_SIZE.width, FIRST_SIZE.height),
            fonts: PreparedFonts::default(),
            picture_textures: super::PictureTextures::default(),
            preparation_times: PreparationTimes {
                device: device_made - started,
                shaders: shaders_compiled - device_made,
            },
            kept_pipelines: pipeline_cache
                .map_or(KeptPipelines::NotKept, OpenedPipelineCache::keep),
        })
    }
}

fn request_device(
    adapter: &wgpu::Adapter,
    keeps_pipelines: bool,
) -> Result<(wgpu::Device, wgpu::Queue), GraphicsCardUnavailable> {
    let required_features = if keeps_pipelines {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features,
        required_limits: adapter.limits(),
        ..wgpu::DeviceDescriptor::default()
    }))
    .map_err(unavailable)
}

fn describe(info: &wgpu::AdapterInfo) -> Adapter {
    Adapter {
        name: info.name.clone(),
        driver: format!("{} {}", info.driver, info.driver_info),
        is_software_driver: info.device_type == wgpu::DeviceType::Cpu,
    }
}
