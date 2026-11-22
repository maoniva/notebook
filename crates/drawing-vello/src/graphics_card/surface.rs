use drawing::FrameSize;

use super::{NotPresented, SURFACE_FORMAT};
use crate::{Image, ImageSize};
use geometry::whole_pixels_u16;

const BYTES_PER_PIXEL: u32 = 4;
const ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// A surface of the graphics card that frames are drawn onto, at its size in device pixels.
///
/// It is one a host made from its window or layer, which presents them there, or one off the screen, which only
/// keeps them to be read back.
pub struct GraphicsCardSurface {
    kind: SurfaceKind,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    needs_configuring: bool,
    last_frame: Option<FrameCopy>,
    readable: bool,
}

enum SurfaceKind {
    Platform(wgpu::Surface<'static>),
    OffScreen(Option<wgpu::Texture>),
}

pub(super) enum NextTexture {
    Platform(wgpu::SurfaceTexture),
    OffScreen(wgpu::Texture),
}

impl NextTexture {
    pub(super) const fn texture(&self) -> &wgpu::Texture {
        match self {
            Self::Platform(surface_texture) => &surface_texture.texture,
            Self::OffScreen(texture) => texture,
        }
    }

    pub(super) fn present(self, queue: &wgpu::Queue) {
        if let Self::Platform(surface_texture) = self {
            queue.present(surface_texture);
        }
    }
}

struct FrameCopy {
    buffer: wgpu::Buffer,
    size: FrameSize,
    bytes_per_row: u32,
}

impl std::fmt::Debug for GraphicsCardSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicsCardSurface")
            .field("size", &self.size())
            .field("readable", &self.readable)
            .finish_non_exhaustive()
    }
}

impl GraphicsCardSurface {
    pub(super) fn on_platform(
        surface: wgpu::Surface<'static>,
        device: &wgpu::Device,
        size: FrameSize,
    ) -> Self {
        Self::new(SurfaceKind::Platform(surface), device, size)
    }

    pub(super) const fn with_alpha_mode(mut self, alpha_mode: wgpu::CompositeAlphaMode) -> Self {
        self.config.alpha_mode = alpha_mode;
        self
    }

    pub(super) const fn with_present_mode(mut self, present_mode: wgpu::PresentMode) -> Self {
        self.config.present_mode = present_mode;
        self
    }

    pub(super) fn off_screen(device: &wgpu::Device, size: FrameSize) -> Self {
        let mut surface = Self::new(SurfaceKind::OffScreen(None), device, size);
        surface.keep_frames_readable();
        surface
    }

    fn new(kind: SurfaceKind, device: &wgpu::Device, size: FrameSize) -> Self {
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: SURFACE_FORMAT,
            width: u32::from(size.width.max(1)),
            height: u32::from(size.height.max(1)),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: Vec::new(),
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        Self {
            kind,
            device: device.clone(),
            config,
            needs_configuring: true,
            last_frame: None,
            readable: false,
        }
    }

    /// The same surface, presenting its frames over what lies behind its layer: where a frame draws nothing, or draws
    /// see-through, what is behind shows, as on a layer laid over another's.
    #[must_use]
    pub const fn see_through(mut self) -> Self {
        self.config.alpha_mode = wgpu::CompositeAlphaMode::PostMultiplied;
        self.needs_configuring = true;
        self
    }

    /// The size frames are drawn at, in device pixels.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        FrameSize {
            width: whole_pixels_u16(self.config.width),
            height: whole_pixels_u16(self.config.height),
        }
    }

    /// Draws the next frames at `size`, in device pixels.
    pub fn set_size(&mut self, size: FrameSize) {
        let (width, height) = (u32::from(size.width.max(1)), u32::from(size.height.max(1)));
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.needs_configuring = true;
        }
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::read_last_frame`]: for a driven window, which
    /// saves the frames it presents. Each frame then costs a copy on the graphics card.
    pub fn keep_frames_readable(&mut self) {
        if !self.readable {
            self.readable = true;
            self.config.usage |= wgpu::TextureUsages::COPY_SRC;
            self.needs_configuring = true;
        }
    }

    /// The pixels of the last frame presented, read back from the graphics card, when frames are kept readable.
    #[must_use]
    pub fn read_last_frame(&self) -> Option<Image> {
        let copy = self.last_frame.as_ref()?;
        let slice = copy.buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let pixels = rgba_rows(&slice.get_mapped_range().ok()?, copy);
        copy.buffer.unmap();
        Image::from_premultiplied_rgba(ImageSize::from(copy.size), &pixels)
    }

    pub(super) fn next_texture(&mut self) -> Result<NextTexture, NotPresented> {
        let configuring = std::mem::take(&mut self.needs_configuring);
        match &mut self.kind {
            SurfaceKind::Platform(surface) => {
                if configuring {
                    surface.configure(&self.device, &self.config);
                }
                match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(texture)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                        Ok(NextTexture::Platform(texture))
                    }
                    other => {
                        self.needs_configuring = true;
                        Err(NotPresented::NoSurfaceTexture(status_name(&other)))
                    }
                }
            }
            SurfaceKind::OffScreen(kept) => {
                if configuring || kept.is_none() {
                    *kept = Some(off_screen_texture(&self.device, &self.config));
                }
                kept.clone()
                    .map(NextTexture::OffScreen)
                    .ok_or(NotPresented::NoSurfaceTexture("OffScreen"))
            }
        }
    }

    pub(super) fn keep_readable(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) {
        if !self.readable {
            return;
        }
        let size = self.size();
        let bytes_per_row =
            (u32::from(size.width) * BYTES_PER_PIXEL).next_multiple_of(ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame kept readable"),
            size: u64::from(bytes_per_row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.last_frame = Some(FrameCopy {
            buffer,
            size,
            bytes_per_row,
        });
    }
}

const fn status_name(status: &wgpu::CurrentSurfaceTexture) -> &'static str {
    match status {
        wgpu::CurrentSurfaceTexture::Success(_) => "Success",
        wgpu::CurrentSurfaceTexture::Suboptimal(_) => "Suboptimal",
        wgpu::CurrentSurfaceTexture::Timeout => "Timeout",
        wgpu::CurrentSurfaceTexture::Occluded => "Occluded",
        wgpu::CurrentSurfaceTexture::Outdated => "Outdated",
        wgpu::CurrentSurfaceTexture::Lost => "Lost",
        wgpu::CurrentSurfaceTexture::Validation => "Validation",
    }
}

fn off_screen_texture(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface off the screen"),
        size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: config.usage,
        view_formats: &[],
    })
}

fn rgba_rows(bgra: &[u8], copy: &FrameCopy) -> Vec<u8> {
    let row_length = usize::from(copy.size.width) * 4;
    let bytes_per_row = usize::try_from(copy.bytes_per_row).unwrap_or(usize::MAX);
    let height = usize::from(copy.size.height);
    let mut rgba = Vec::with_capacity(row_length * height);
    for row in bgra.chunks(bytes_per_row).take(height) {
        rgba.extend_from_slice(&row[..row_length]);
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        *pixel = rgba_from_bgra(u32::from_le_bytes(*pixel)).to_le_bytes();
    }
    rgba
}

const fn rgba_from_bgra(bgra: u32) -> u32 {
    let green_and_alpha = bgra & 0xFF00_FF00;
    let red = (bgra >> 16) & 0xFF;
    let blue = (bgra & 0xFF) << 16;
    green_and_alpha | red | blue
}
