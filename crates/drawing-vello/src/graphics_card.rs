mod driver;
#[cfg(feature = "measuring")]
pub mod measuring;
mod platform_surface;
mod preparation;
mod surface;

use std::collections::HashMap;
use std::sync::Arc;

use drawing::{DisplayList, FrameRenderer, FrameSize, GlyphRun};
use geometry::Scale;
use vello_cpu::kurbo::{self, Affine};
use vello_cpu::peniko;

pub use preparation::{
    Adapter, KeptPipelines, PreparationSettings, PreparationTimes, RendererPreparation,
};
pub use surface::GraphicsCardSurface;

use crate::display_list_drawing::{
    BlurredRoundedRect, PictureKey, PreparedFont, PreparedFonts, VelloCanvas, draw_display_list,
    picture_paint, vello_glyphs,
};

const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const FIRST_SIZE: FrameSize = FrameSize {
    width: 1,
    height: 1,
};

/// Why the graphics card cannot draw: there is none the graphics library can use, or it refused a device or a
/// surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsCardUnavailable {
    /// What failed, as the graphics library said it.
    pub reason: String,
}

impl std::fmt::Display for GraphicsCardUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the graphics card cannot draw: {}", self.reason)
    }
}

impl std::error::Error for GraphicsCardUnavailable {}

fn unavailable(reason: impl std::fmt::Display) -> GraphicsCardUnavailable {
    GraphicsCardUnavailable {
        reason: reason.to_string(),
    }
}

/// Why a frame did not reach the surface, which leaves the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The surface gave no texture to draw onto, for the reason the graphics library named, such as `Occluded` when
    /// the window cannot be seen or `Outdated` when it changed size; it is set up again for the next frame.
    NoSurfaceTexture(&'static str),
    /// The renderer refused the frame.
    Refused(String),
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoSurfaceTexture(status) => format!("reason=no_surface_texture status={status}"),
            Self::Refused(why) => format!("reason=refused {why}"),
        }
    }
}

/// Draws display lists onto surfaces of the graphics card with `vello_gpu`, and presents them there, keeping its
/// compiled shaders and what it prepared for each font between frames.
///
/// Each frame is drawn onto the surface's next texture, at the surface's size, and presented. When the surface's
/// layer presents with the platform's transaction, the frame reaches the screen with the commit that follows.
pub struct GraphicsCardRenderer {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    adapter_description: Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: vello_gpu::Renderer,
    resources: vello_gpu::Resources,
    scene: vello_gpu::Scene,
    fonts: PreparedFonts,
    picture_textures: PictureTextures,
    preparation_times: PreparationTimes,
    kept_pipelines: KeptPipelines,
}

impl std::fmt::Debug for GraphicsCardRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardRenderer")
            .field("adapter", &self.adapter_description)
            .field("font_count", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

impl GraphicsCardRenderer {
    /// A surface off the screen of `size` device pixels, whose frames are kept to be read back with
    /// [`GraphicsCardSurface::read_last_frame`], for a check of the pixels the graphics card draws.
    #[must_use]
    pub fn off_screen_surface(&self, size: FrameSize) -> GraphicsCardSurface {
        GraphicsCardSurface::off_screen(&self.device, size)
    }

    /// How long making the graphics card ready took, on its own thread.
    #[must_use]
    pub const fn preparation_times(&self) -> PreparationTimes {
        self.preparation_times
    }

    /// The adapter frames are drawn with.
    #[must_use]
    pub const fn adapter(&self) -> &Adapter {
        &self.adapter_description
    }

    /// Whether the pipelines were found compiled from an earlier launch, or kept for the next one.
    #[must_use]
    pub const fn kept_pipelines(&self) -> &KeptPipelines {
        &self.kept_pipelines
    }
}

impl FrameRenderer for GraphicsCardRenderer {
    type Target = GraphicsCardSurface;
    type NotDrawn = NotPresented;

    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut GraphicsCardSurface,
    ) -> Result<(), NotPresented> {
        #[cfg(feature = "measuring")]
        let mut timer = measuring::PartsTimer::start();
        let texture = target.next_texture()?;
        #[cfg(feature = "measuring")]
        timer.got_texture();
        let view = texture
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.scene
            .reset_and_resize(target.size().width, target.size().height);
        let mut texture_bindings = vello_gpu::TextureBindings::new();
        let mut canvas = GraphicsCardCanvas {
            scene: &mut self.scene,
            resources: &mut self.resources,
            transform: Affine::IDENTITY,
            pictures: PictureUploads {
                device: &self.device,
                queue: &self.queue,
                textures: &mut self.picture_textures,
                bindings: &mut texture_bindings,
            },
        };
        let _skipped_glyph_count =
            draw_display_list(&mut canvas, &mut self.fonts, display_list, scale);
        #[cfg(feature = "measuring")]
        timer.built_scene();
        self.renderer
            .render(
                &self.scene,
                &mut self.resources,
                &mut encoder,
                vello_gpu::RenderTarget {
                    view: &view,
                    depth_view: None,
                },
                &texture_bindings,
                vello_gpu::RenderOptions::default(),
            )
            .map_err(|error| NotPresented::Refused(error.to_string()))?;
        #[cfg(feature = "measuring")]
        timer.rendered();
        target.keep_readable(&mut encoder, texture.texture());
        self.queue.submit([encoder.finish()]);
        #[cfg(feature = "measuring")]
        timer.submitted(&self.device, &self.queue);
        texture.present(&self.queue);
        #[cfg(feature = "measuring")]
        timer.presented();
        Ok(())
    }
}

struct GraphicsCardCanvas<'a> {
    scene: &'a mut vello_gpu::Scene,
    resources: &'a mut vello_gpu::Resources,
    transform: Affine,
    pictures: PictureUploads<'a>,
}

/// The texture of each glyph picture drawn so far, kept between frames, with the texture id it is bound under.
#[derive(Default)]
pub struct PictureTextures {
    textures: HashMap<PictureKey, (vello_gpu::TextureId, wgpu::TextureView)>,
}

struct PictureUploads<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    textures: &'a mut PictureTextures,
    bindings: &'a mut vello_gpu::TextureBindings,
}

impl PictureUploads<'_> {
    fn bound_texture(
        &mut self,
        key: PictureKey,
        picture: &vello_cpu::Pixmap,
    ) -> vello_gpu::TextureId {
        let next_id = vello_gpu::TextureId(self.textures.textures.len() as u64);
        let (device, queue) = (self.device, self.queue);
        let (id, view) = self
            .textures
            .textures
            .entry(key)
            .or_insert_with(|| (next_id, upload_picture(device, queue, picture)));
        self.bindings.insert(*id, view.clone());
        *id
    }
}

fn upload_picture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pixmap: &vello_cpu::Pixmap,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: u32::from(pixmap.width()),
        height: u32::from(pixmap.height()),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glyph picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        pixmap.data_as_u8_slice(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * size.width),
            rows_per_image: Some(size.height),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

const LARGEST_ATLAS_GLYPH_PIXELS: f64 = 128.0;

impl VelloCanvas for GraphicsCardCanvas<'_> {
    fn set_transform(&mut self, transform: Affine) {
        self.transform = transform;
        self.scene.set_transform(transform);
    }

    fn set_paint(&mut self, colour: peniko::Color) {
        self.scene.set_paint(colour);
    }

    fn set_gradient(&mut self, gradient: peniko::Gradient) {
        self.scene.set_paint(gradient);
    }

    fn fill_rect(&mut self, rect: &kurbo::Rect) {
        self.scene.fill_rect(rect);
    }

    fn fill_path(&mut self, path: &kurbo::BezPath) {
        self.scene.fill_path(path);
    }

    fn fill_path_with_blurred_rounded_rect(
        &mut self,
        path: &kurbo::BezPath,
        blurred: &BlurredRoundedRect,
    ) {
        self.scene.set_fill_rule(peniko::Fill::EvenOdd);
        self.scene.fill_blurred_rounded_rect_in(
            path,
            &blurred.rect,
            blurred.corner_radius,
            blurred.vello_blur_deviation,
            false,
        );
        self.scene.set_fill_rule(peniko::Fill::NonZero);
    }

    fn stroke_path(&mut self, path: &kurbo::BezPath, width: f64) {
        self.scene.set_stroke(
            kurbo::Stroke::new(width)
                .with_caps(kurbo::Cap::Round)
                .with_join(kurbo::Join::Round),
        );
        self.scene.stroke_path(path);
    }

    fn push_clip(&mut self, path: &kurbo::BezPath) {
        self.scene.push_clip_layer(path);
    }

    fn pop_clip(&mut self) {
        self.scene.pop_layer();
    }

    fn push_opacity(&mut self, opacity: f32) {
        self.scene.push_opacity_layer(opacity);
    }

    fn pop_opacity(&mut self) {
        self.scene.pop_layer();
    }

    fn fill_picture(
        &mut self,
        key: PictureKey,
        picture: &Arc<vello_cpu::Pixmap>,
        transform: Affine,
    ) {
        let texture_id = self.pictures.bound_texture(key, picture);
        self.scene.set_transform(transform);
        self.scene
            .set_paint(picture_paint(vello_gpu::ImageSource::external_texture(
                texture_id,
                vello_gpu::TextureRegion::Full,
                true,
            )));
        self.scene.fill_rect(&kurbo::Rect::new(
            0.0,
            0.0,
            f64::from(picture.width()),
            f64::from(picture.height()),
        ));
    }

    fn fill_glyphs(&mut self, font: &PreparedFont, glyph_run: &GlyphRun) -> usize {
        let pixels_per_em = f64::from(glyph_run.font_size) * self.transform.as_coeffs()[0].abs();
        if font.has_picture_glyphs && pixels_per_em > LARGEST_ATLAS_GLYPH_PIXELS {
            return glyph_run.glyphs.len();
        }
        self.scene
            .glyph_run(self.resources, &font.vello_font)
            .atlas_cache(true)
            .font_size(glyph_run.font_size)
            .normalized_coords(&glyph_run.normalized_coords)
            .hint(true)
            .fill_glyphs(vello_glyphs(glyph_run))
            .map_or_else(|error| error.skipped_count, |()| 0)
    }
}
