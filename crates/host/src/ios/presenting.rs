use std::ptr;

use drawing_cpu::Image;
use objc2_core_foundation::{CFData, CFType};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGDataProvider, CGImage, CGImageAlphaInfo,
};
use objc2_ui_kit::UIView;

const BYTES_PER_PIXEL: usize = 4;

pub fn present(view: &UIView, image: &Image, scale: f64) {
    let width = usize::from(image.width());
    let height = usize::from(image.height());
    if width == 0 || height == 0 {
        return;
    }
    let data = CFData::from_bytes(image.premultiplied_rgba());
    let provider = CGDataProvider::with_cf_data(Some(&data));
    let colour_space = CGColorSpace::new_device_rgb();
    // SAFETY: `decode` is null, which CGImageCreate takes as no decode array, and the sizes describe the bytes the
    // provider holds: `height` rows of `width` pixels of four premultiplied bytes each.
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
        return;
    };
    let contents: &CFType = &cg_image;
    let layer = view.layer();
    layer.setContentsScale(scale);
    // SAFETY: a layer's contents may be a CGImage, which is what is passed, and the layer retains it.
    unsafe { layer.setContents(Some(contents.as_ref())) };
}
