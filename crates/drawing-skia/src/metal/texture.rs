use drawing::FrameSize;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::MTLTexture;

use crate::Image;

/// A Metal texture a frame is drawn onto, such as the texture of a layer's next drawable.
///
/// When it is kept readable, the frame drawn onto it is read back to memory, for a driven window that saves the
/// frames it presents.
pub struct MetalTexture {
    texture: Retained<ProtocolObject<dyn MTLTexture>>,
    readable: bool,
    drawn_image: Option<Image>,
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
            drawn_image: None,
        }
    }

    /// Reads each frame drawn from now on back to memory, for [`Self::drawn_image`], or stops.
    pub const fn keep_readable(&mut self, readable: bool) {
        self.readable = readable;
    }

    pub(super) const fn readable(&self) -> bool {
        self.readable
    }

    pub(super) fn texture(&self) -> &ProtocolObject<dyn MTLTexture> {
        &self.texture
    }

    pub(super) fn set_drawn_image(&mut self, image: Option<Image>) {
        self.drawn_image = image;
    }

    /// The frame last drawn onto the texture, read back, while it is kept readable.
    #[must_use]
    pub const fn drawn_image(&self) -> Option<&Image> {
        self.drawn_image.as_ref()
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
