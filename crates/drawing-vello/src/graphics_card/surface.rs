use drawing::FrameSize;

use super::{NotPresented, SURFACE_FORMAT};
use crate::{Image, ImageSize};

const BYTES_PER_PIXEL: u32 = 4;
const ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// A surface of the graphics card that a host made from its window or layer, which frames are drawn onto and
/// presented on, at its size in device pixels.
pub struct GraphicsCardSurface {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    needs_configuring: bool,
    last_frame: Option<FrameCopy>,
    readable: bool,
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
    pub(super) fn new(
        surface: wgpu::Surface<'static>,
        adapter_device: &wgpu::Device,
        size: FrameSize,
    ) -> Self {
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
            surface,
            device: adapter_device.clone(),
            config,
            needs_configuring: true,
            last_frame: None,
            readable: false,
        }
    }

    /// The size frames are drawn at, in device pixels.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        FrameSize {
            width: u16::try_from(self.config.width).unwrap_or(u16::MAX),
            height: u16::try_from(self.config.height).unwrap_or(u16::MAX),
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

    pub(super) fn next_texture(
        &mut self,
        device: &wgpu::Device,
    ) -> Result<wgpu::SurfaceTexture, NotPresented> {
        if std::mem::take(&mut self.needs_configuring) {
            self.surface.configure(device, &self.config);
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Ok(texture),
            _ => {
                self.needs_configuring = true;
                Err(NotPresented::NoSurfaceTexture)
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

fn rgba_rows(bgra: &[u8], copy: &FrameCopy) -> Vec<u8> {
    let row_length = usize::from(copy.size.width) * 4;
    let bytes_per_row = usize::try_from(copy.bytes_per_row).unwrap_or(usize::MAX);
    bgra.chunks(bytes_per_row)
        .take(usize::from(copy.size.height))
        .flat_map(|row| row[..row_length].as_chunks::<4>().0)
        .flat_map(|[blue, green, red, alpha]| [*red, *green, *blue, *alpha])
        .collect()
}
