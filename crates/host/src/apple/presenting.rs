use std::ptr;

use drawing_vello::Image;
use objc2_core_foundation::{CFData, CFType};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_quartz_core::CALayer;

const BYTES_PER_PIXEL: usize = 4;

/// Why a frame did not reach the screen, which leaves the last frame presented there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The image held no pixels.
    EmptyImage,
    /// The image held a different number of bytes from its width times its height times four.
    WrongByteCount,
    /// Core Graphics could not make an image of the pixels.
    NoCoreGraphicsImage,
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::EmptyImage => "reason=empty_image",
            Self::WrongByteCount => "reason=wrong_byte_count",
            Self::NoCoreGraphicsImage => "reason=no_core_graphics_image",
        }
    }
}

/// Sets `image` as `layer`'s contents, `scale` device pixels to a point, so that it reaches the screen at the
/// commit that follows.
pub fn present(layer: &CALayer, image: &Image, scale: f64) -> Result<(), NotPresented> {
    let width = usize::from(image.width());
    let height = usize::from(image.height());
    if width == 0 || height == 0 {
        return Err(NotPresented::EmptyImage);
    }
    let pixels = image.premultiplied_rgba();
    if pixels.len() != width * height * BYTES_PER_PIXEL {
        return Err(NotPresented::WrongByteCount);
    }
    let data = CFData::from_bytes(pixels);
    let provider = CGDataProvider::with_cf_data(Some(&data));
    let colour_space = CGColorSpace::new_device_rgb();
    // SAFETY: `decode` is null, which CGImageCreate takes as no decode array, and the sizes describe the bytes the
    // provider holds: `height` rows of `width` pixels of four premultiplied bytes each, which the length checked
    // above confirms.
    let cg_image = unsafe {
        CGImage::new(
            width,
            height,
            8,
            BYTES_PER_PIXEL * 8,
            width * BYTES_PER_PIXEL,
            colour_space.as_deref(),
            CGBitmapInfo::from_bits_retain(CGImageAlphaInfo::PremultipliedLast.0),
            provider.as_deref(),
            ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    };
    let Some(cg_image) = cg_image else {
        return Err(NotPresented::NoCoreGraphicsImage);
    };
    let contents: &CFType = &cg_image;
    layer.setContentsScale(scale);
    // SAFETY: a layer's contents may be a CGImage, which is what is passed, and the layer retains it.
    unsafe { layer.setContents(Some(contents.as_ref())) };
    Ok(())
}
