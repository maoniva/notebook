//! Composing kept textures with a pipeline of our own: one textured rectangle for each, drawn in one render pass,
//! with none of the renderer's scene, to learn how much of composing's time on the graphics card is the renderer's
//! way of drawing an image.

use super::{KeptTexture, PartsTimer};
use crate::graphics_card::{
    GraphicsCardRenderer, GraphicsCardSurface, NotPresented, SURFACE_FORMAT,
};

const SHADER: &str = "
struct Place {
    left_width_height: vec4<f32>,
}

@group(0) @binding(0) var kept: texture_2d<f32>;
@group(0) @binding(1) var kept_sampler: sampler;
@group(0) @binding(2) var<uniform> place: Place;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn corner(@builtin(vertex_index) index: u32) -> Corner {
    let unit = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    var out: Corner;
    out.position = vec4<f32>(
        place.left_width_height.x + unit.x * place.left_width_height.y,
        1.0 - unit.y * place.left_width_height.z,
        0.0,
        1.0,
    );
    out.at = unit;
    return out;
}

@fragment
fn texel(corner: Corner) -> @location(0) vec4<f32> {
    return textureSample(kept, kept_sampler, corner.at);
}
";
const PLACE_BYTES: u64 = 16;

struct Rectangle {
    view: wgpu::TextureView,
    place: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// The pipeline that draws a kept texture as one rectangle, and what it keeps for each texture it last drew.
pub struct PlainComposing {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    rectangles: Vec<Rectangle>,
}

impl std::fmt::Debug for PlainComposing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlainComposing")
            .field("rectangles", &self.rectangles.len())
            .finish_non_exhaustive()
    }
}

fn place_bytes(left: f64, kept: &KeptTexture, target: &GraphicsCardSurface) -> [u8; 16] {
    let (width, height) = (
        f64::from(target.size().width.max(1)),
        f64::from(target.size().height.max(1)),
    );
    let values = [
        2.0 * left / width - 1.0,
        2.0 * f64::from(kept.size.width) / width,
        2.0 * f64::from(kept.size.height) / height,
        0.0,
    ];
    let mut bytes = [0_u8; 16];
    for (value, chunk) in values.iter().zip(bytes.as_chunks_mut::<4>().0) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a place on the surface fits a float"
        )]
        let value = *value as f32;
        *chunk = value.to_le_bytes();
    }
    bytes
}

impl GraphicsCardRenderer {
    /// Makes the pipeline that [`Self::compose_kept_textures_plainly`] draws with.
    #[must_use]
    pub fn plain_composing(&self) -> PlainComposing {
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("plain composing"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("plain composing"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("corner"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("texel"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(SURFACE_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
        let sampler = self
            .device
            .create_sampler(&wgpu::SamplerDescriptor::default());
        PlainComposing {
            pipeline,
            sampler,
            rectangles: Vec::new(),
        }
    }

    fn rectangle_of(&self, composing: &PlainComposing, kept: &KeptTexture) -> Rectangle {
        let place = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("plain composing place"),
            size: PLACE_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plain composing"),
            layout: &composing.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&kept.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&composing.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: place.as_entire_binding(),
                },
            ],
        });
        Rectangle {
            view: kept.view.clone(),
            place,
            bind_group,
        }
    }

    /// Draws each of `placed`, a kept texture with how far right of the target's left edge its own left edge goes in
    /// device pixels, as one rectangle onto `target`'s next texture, in one render pass of `composing`'s pipeline, and
    /// presents it. The parts' times are given by [`take_drawn_parts`](super::take_drawn_parts).
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the surface.
    pub fn compose_kept_textures_plainly(
        &mut self,
        composing: &mut PlainComposing,
        placed: &[(&KeptTexture, f64)],
        target: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        let mut timer = PartsTimer::start();
        let texture = target.next_texture()?;
        timer.got_texture();
        let view = texture
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        let same = composing.rectangles.len() == placed.len()
            && composing
                .rectangles
                .iter()
                .zip(placed)
                .all(|(rectangle, (kept, _))| rectangle.view == kept.view);
        if !same {
            composing.rectangles = placed
                .iter()
                .map(|(kept, _)| self.rectangle_of(composing, kept))
                .collect();
        }
        for (rectangle, (kept, left)) in composing.rectangles.iter().zip(placed) {
            self.queue
                .write_buffer(&rectangle.place, 0, &place_bytes(*left, kept, target));
        }
        timer.built_scene();
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("plain composing"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&composing.pipeline);
            for rectangle in &composing.rectangles {
                pass.set_bind_group(0, &rectangle.bind_group, &[]);
                pass.draw(0..4, 0..1);
            }
        }
        timer.rendered();
        target.keep_readable(&mut encoder, texture.texture());
        self.queue.submit([encoder.finish()]);
        timer.submitted(&self.device, &self.queue);
        texture.present(&self.queue);
        timer.presented();
        Ok(())
    }
}
