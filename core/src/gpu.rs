use std::ffi::c_void;
use std::time::Instant;

use vello::peniko::Color;
use vello::wgpu;

use crate::gpu_clock::{GpuClock, host_seconds};
use crate::pill_layer::{PillSurface, create_target};
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene};

pub fn millis(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StartupTimes {
    pub instance_ms: f64,
    pub surface_ms: f64,
    pub adapter_ms: f64,
    pub device_ms: f64,
    pub renderer_ms: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DrawTimes {
    pub acquire_ms: f64,
    pub encode_ms: f64,
    pub present_ms: f64,
    pub gpu_ms: f64,
    pub frame: u64,
}

pub struct Gpu {
    instance: wgpu::Instance,
    pill: Option<PillSurface>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    config: wgpu::SurfaceConfiguration,
    target: wgpu::TextureView,
    blitter: wgpu::util::TextureBlitter,
    pub antialiasing: AaConfig,
    pub wait_for_gpu: bool,
    pub clock: GpuClock,
    frames: u64,
}

const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

impl Gpu {
    pub unsafe fn new(
        layer: *mut c_void,
        width: u32,
        height: u32,
        support: AaSupport,
    ) -> Result<(Self, StartupTimes), String> {
        let mut times = StartupTimes::default();
        let started = Instant::now();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        times.instance_ms = millis(started);
        let started = Instant::now();
        let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer);
        let surface = unsafe { instance.create_surface_unsafe(target) }.map_err(|error| error.to_string())?;
        times.surface_ms = millis(started);
        let started = Instant::now();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|error| error.to_string())?;
        times.adapter_ms = millis(started);
        let started = Instant::now();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: adapter.limits(),
            ..wgpu::DeviceDescriptor::default()
        }))
            .map_err(|error| error.to_string())?;
        times.device_ms = millis(started);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: SURFACE_FORMAT,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let started = Instant::now();
        let renderer = Renderer::new(
            &device,
            RendererOptions {
                use_cpu: false,
                antialiasing_support: support,
                num_init_threads: None,
                pipeline_cache: None,
            },
        )
        .map_err(|error| error.to_string())?;
        times.renderer_ms = millis(started);
        let target = create_target(&device, width, height);
        let blitter = wgpu::util::TextureBlitter::new(&device, SURFACE_FORMAT);
        let gpu = Self {
            instance,
            pill: None,
            surface,
            device,
            queue,
            renderer,
            config,
            target,
            blitter,
            antialiasing: AaConfig::Area,
            wait_for_gpu: false,
            clock: GpuClock::default(),
            frames: 0,
        };
        Ok((gpu, times))
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.config.width && height == self.config.height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.target = create_target(&self.device, width, height);
    }

    pub unsafe fn attach_pill(&mut self, layer: *mut c_void, width: u32, height: u32) -> Result<(), String> {
        let pill = unsafe { PillSurface::new(&self.instance, &self.device, layer, width, height) }?;
        self.pill = Some(pill);
        Ok(())
    }

    pub fn draw_pill(&mut self, scene: &Scene) -> bool {
        match self.pill.as_mut() {
            Some(pill) => pill.draw(&self.device, &self.queue, &mut self.renderer, scene),
            None => false,
        }
    }

    pub fn draw(&mut self, scene: &Scene, background: Color) -> Option<DrawTimes> {
        let mut times = DrawTimes::default();
        let started = Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return None;
            }
        };
        times.acquire_ms = millis(started);
        let started = Instant::now();
        let params = RenderParams {
            base_color: background,
            width: self.config.width,
            height: self.config.height,
            antialiasing_method: self.antialiasing,
        };
        self.renderer
            .render_to_texture(&self.device, &self.queue, scene, &self.target, &params)
            .ok()?;
        let submitted = host_seconds();
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.blitter.copy(&self.device, &mut encoder, &self.target, &view);
        self.frames += 1;
        times.frame = self.frames;
        let mut marker = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.clock.watch(&mut marker, self.frames, submitted);
        self.queue.submit([encoder.finish(), marker.finish()]);
        times.encode_ms = millis(started);
        let started = Instant::now();
        self.queue.present(frame);
        times.present_ms = millis(started);
        if self.wait_for_gpu {
            let started = Instant::now();
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            times.gpu_ms = millis(started);
        }
        Some(times)
    }
}
