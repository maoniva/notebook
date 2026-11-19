use std::ffi::c_void;

use vello::peniko::Color;
use vello::wgpu;
use vello::{RenderParams, Renderer, Scene};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

pub struct PillSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    target: wgpu::TextureView,
    premultiplier: wgpu::util::TextureBlitter,
}

fn premultiplying() -> wgpu::BlendState {
    wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
    }
}

impl PillSurface {
    pub unsafe fn new(
        instance: &wgpu::Instance,
        device: &wgpu::Device,
        layer: *mut c_void,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer);
        let surface = unsafe { instance.create_surface_unsafe(target) }.map_err(|error| error.to_string())?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: FORMAT,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::PostMultiplied,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(device, &config);
        let premultiplier = wgpu::util::TextureBlitterBuilder::new(device, FORMAT)
            .blend_state(premultiplying())
            .build();
        Ok(Self {
            surface,
            config,
            target: create_target(device, width, height),
            premultiplier,
        })
    }

    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, renderer: &mut Renderer, scene: &Scene) -> bool {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => {
                self.surface.configure(device, &self.config);
                return false;
            }
        };
        let params = RenderParams {
            base_color: Color::TRANSPARENT,
            width: self.config.width,
            height: self.config.height,
            antialiasing_method: vello::AaConfig::Area,
        };
        if renderer.render_to_texture(device, queue, scene, &self.target, &params).is_err() {
            return false;
        }
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        self.premultiplier.copy(device, &mut encoder, &self.target, &view);
        queue.submit([encoder.finish()]);
        queue.present(frame);
        true
    }
}

pub fn create_target(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
