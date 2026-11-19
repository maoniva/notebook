use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize};
use geometry::{Rect, Scale};
use vello::kurbo::{self, Affine, Shape as _};
use vello::peniko::{self, Blob};

use super::NotPresented;
use crate::{Image, ImageSize, ProcessorRenderer};

const MEASURED_RENDERER_VARIABLE: &str = "NOTEBOOK_RENDERER_FOR_MEASURING";
const PROCESSOR_WORKER_THREADS: u16 = 4;

/// What draws instead of `vello_gpu` while the renderers are compared, named by the environment variable
/// `NOTEBOOK_RENDERER_FOR_MEASURING`: `vello` for classic vello, `processor-image` for the image drawn on the
/// processor and shown through the same surface.
pub enum MeasuredRenderer {
    ClassicVello(Box<ClassicVello>),
    ProcessorImage(Box<ProcessorImage>),
}

pub struct MeasuredFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub size: FrameSize,
    pub view: &'a wgpu::TextureView,
}

pub struct ClassicVello {
    renderer: vello::Renderer,
    blitter: wgpu::util::TextureBlitter,
    target: Option<(FrameSize, wgpu::Texture)>,
}

pub struct ProcessorImage {
    renderer: ProcessorRenderer,
    blitter: wgpu::util::TextureBlitter,
    target: Option<(FrameSize, wgpu::Texture)>,
}

impl MeasuredRenderer {
    pub fn chosen(device: &wgpu::Device) -> Option<Self> {
        let blitter = wgpu::util::TextureBlitter::new(device, super::SURFACE_FORMAT);
        match std::env::var(MEASURED_RENDERER_VARIABLE).ok()?.as_str() {
            "vello" => {
                let renderer = vello::Renderer::new(
                    device,
                    vello::RendererOptions {
                        use_cpu: false,
                        antialiasing_support: vello::AaSupport::area_only(),
                        num_init_threads: None,
                        pipeline_cache: None,
                    },
                )
                .ok()?;
                Some(Self::ClassicVello(Box::new(ClassicVello {
                    renderer,
                    blitter,
                    target: None,
                })))
            }
            "processor-image" => Some(Self::ProcessorImage(Box::new(ProcessorImage {
                renderer: ProcessorRenderer::new(PROCESSOR_WORKER_THREADS),
                blitter,
                target: None,
            }))),
            _ => None,
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            Self::ClassicVello(_) => "vello",
            Self::ProcessorImage(_) => "processor-image",
        }
    }

    pub fn draw(
        &mut self,
        frame: &mut MeasuredFrame<'_>,
        display_list: &DisplayList,
        scale: Scale,
    ) -> Result<(), NotPresented> {
        let (device, queue, size, view) = (frame.device, frame.queue, frame.size, frame.view);
        let encoder = &mut *frame.encoder;
        match self {
            Self::ClassicVello(classic) => {
                let texture = kept_texture(device, &mut classic.target, size);
                let source = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let scene = classic_scene(display_list, scale);
                classic
                    .renderer
                    .render_to_texture(
                        device,
                        queue,
                        &scene,
                        &source,
                        &vello::RenderParams {
                            base_color: peniko::Color::TRANSPARENT,
                            width: u32::from(size.width),
                            height: u32::from(size.height),
                            antialiasing_method: vello::AaConfig::Area,
                        },
                    )
                    .map_err(|error| NotPresented::Refused(error.to_string()))?;
                classic.blitter.copy(device, encoder, &source, view);
            }
            Self::ProcessorImage(processor) => {
                let mut image = Image::blank(ImageSize::from(size));
                let Ok(()) = processor
                    .renderer
                    .draw_frame(display_list, scale, &mut image);
                let texture = kept_texture(device, &mut processor.target, size);
                queue.write_texture(
                    texture.as_image_copy(),
                    image.premultiplied_rgba(),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(u32::from(size.width) * 4),
                        rows_per_image: None,
                    },
                    texture.size(),
                );
                let source = texture.create_view(&wgpu::TextureViewDescriptor::default());
                processor.blitter.copy(device, encoder, &source, view);
            }
        }
        Ok(())
    }
}

fn kept_texture<'a>(
    device: &wgpu::Device,
    kept: &'a mut Option<(FrameSize, wgpu::Texture)>,
    size: FrameSize,
) -> &'a wgpu::Texture {
    if kept
        .as_ref()
        .is_none_or(|(kept_size, _)| *kept_size != size)
    {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("measured renderer's target"),
            size: wgpu::Extent3d {
                width: u32::from(size.width),
                height: u32::from(size.height),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        *kept = Some((size, texture));
    }
    kept.as_ref()
        .map_or_else(|| unreachable!(), |(_, texture)| texture)
}

fn classic_scene(display_list: &DisplayList, scale: Scale) -> vello::Scene {
    let mut scene = vello::Scene::new();
    let scaling = Affine::scale(f64::from(scale.0));
    for item in display_list.items() {
        match item {
            DisplayItem::FillRect { rect, colour } => {
                scene.fill(
                    peniko::Fill::NonZero,
                    scaling,
                    paint_of(*colour),
                    None,
                    &kurbo_rect(*rect),
                );
            }
            DisplayItem::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => {
                let rounded =
                    kurbo::RoundedRect::from_rect(kurbo_rect(*rect), f64::from(*corner_radius));
                scene.fill(
                    peniko::Fill::NonZero,
                    scaling,
                    paint_of(*colour),
                    None,
                    &rounded.to_path(0.01),
                );
            }
            DisplayItem::GlyphRun(run) => {
                let font = peniko::FontData::new(
                    Blob::new(std::sync::Arc::clone(run.font.shared_bytes())),
                    run.font.index(),
                );
                scene
                    .draw_glyphs(&font)
                    .font_size(run.font_size)
                    .transform(
                        scaling
                            * Affine::translate((f64::from(run.origin.x), f64::from(run.origin.y))),
                    )
                    .normalized_coords(&run.normalized_coords)
                    .hint(true)
                    .brush(paint_of(run.colour))
                    .draw(
                        peniko::Fill::NonZero,
                        run.glyphs.iter().map(|glyph| vello::Glyph {
                            id: glyph.id,
                            x: glyph.place.x,
                            y: glyph.place.y,
                        }),
                    );
            }
        }
    }
    scene
}

fn kurbo_rect(rect: Rect) -> kurbo::Rect {
    kurbo::Rect::new(
        f64::from(rect.origin.x),
        f64::from(rect.origin.y),
        f64::from(rect.origin.x + rect.size.width),
        f64::from(rect.origin.y + rect.size.height),
    )
}

const fn paint_of(colour: Colour) -> peniko::Color {
    peniko::Color::from_rgba8(colour.red, colour.green, colour.blue, colour.alpha)
}
