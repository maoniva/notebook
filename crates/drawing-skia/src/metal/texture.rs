use drawing::FrameSize;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{MTLPixelFormat, MTLTexture};

/// What a texture is made as, for drawing off the screen as a frame onto it would be drawn: its size in device pixels
/// and its pixel format, with one sample to a pixel, as every layer's drawable has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureLike {
    /// The width and height, in device pixels.
    pub size: FrameSize,
    /// The pixel format.
    pub pixel_format: MTLPixelFormat,
}

/// A Metal texture a frame is drawn onto, such as the texture of a layer's next drawable.
///
/// When it is kept readable, the graphics card copies the frame drawn onto it, to be read back to memory later with
/// [`crate::GraphicsCardRenderer::read_back`], for a driven window that saves the frames it presents. Nothing waits
/// for the graphics card while the frame is drawn and presented.
pub struct MetalTexture {
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    readable: bool,
    drawn_frame: Option<DrawnFrame>,
}

/// A copy the graphics card keeps of a frame drawn onto a readable [`MetalTexture`], not yet read back to memory.
#[derive(Clone)]
pub struct DrawnFrame {
    pub(super) copy: skia_safe::Image,
    pub(super) size: FrameSize,
}

impl std::fmt::Debug for DrawnFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DrawnFrame")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for MetalTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetalTexture")
            .field("size", &self.size())
            .field("readable", &self.readable)
            .finish_non_exhaustive()
    }
}

impl MetalTexture {
    /// The texture `texture`, such as a layer's drawable's, which must be one Skia can draw onto: in the pixel format
    /// `BGRA8Unorm`, and usable as a render target and read by a shader, which a `CAMetalLayer` gives once its
    /// `framebufferOnly` is off.
    #[must_use]
    pub const fn new(texture: Retained<ProtocolObject<dyn MTLTexture>>) -> Self {
        Self {
            texture,
            readable: false,
            drawn_frame: None,
        }
    }

    /// What the texture is made as: its size and pixel format.
    #[must_use]
    pub fn like(&self) -> TextureLike {
        TextureLike {
            size: self.size(),
            pixel_format: self.texture.pixelFormat(),
        }
    }

    /// Keeps a copy of each frame drawn from now on, for [`Self::take_drawn_frame`], or stops.
    pub const fn keep_readable(&mut self, readable: bool) {
        self.readable = readable;
    }

    pub(super) const fn readable(&self) -> bool {
        self.readable
    }

    pub(super) fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture
    }

    pub(super) fn set_drawn_frame(&mut self, drawn_frame: Option<DrawnFrame>) {
        self.drawn_frame = drawn_frame;
    }

    /// The copy of the frame last drawn onto the texture, while it is kept readable.
    #[must_use]
    pub const fn take_drawn_frame(&mut self) -> Option<DrawnFrame> {
        self.drawn_frame.take()
    }

    /// The texture's size, in device pixels.
    #[must_use]
    pub fn size(&self) -> FrameSize {
        FrameSize {
            width: u16::try_from(self.texture.width()).unwrap_or(u16::MAX),
            height: u16::try_from(self.texture.height()).unwrap_or(u16::MAX),
        }
    }
}
