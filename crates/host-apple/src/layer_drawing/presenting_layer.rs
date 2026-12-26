use drawing::FrameSize;
use drawing_skia::{GraphicsCardRenderer, MetalTexture};
use geometry::Scale;
use objc2::rc::Retained;
use objc2_core_foundation::CGSize;
use objc2_metal::MTLPixelFormat;
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer, kCAGravityTopLeft};

use super::{Drawable, NotPresented};

pub fn next_texture(layer: &CAMetalLayer) -> Result<(Drawable, MetalTexture), NotPresented> {
    let drawable = layer.nextDrawable().ok_or(NotPresented::NoDrawable)?;
    let texture = MetalTexture::new(drawable.texture());
    Ok((drawable, texture))
}

pub fn fit_layer(layer: &CAMetalLayer, scale: Scale, size: FrameSize) {
    layer.setContentsScale(f64::from(scale.0));
    layer.setDrawableSize(CGSize::new(
        f64::from(size.width.max(1)),
        f64::from(size.height.max(1)),
    ));
}

pub fn presenting_layer(renderer: &GraphicsCardRenderer) -> Retained<CAMetalLayer> {
    let layer = CAMetalLayer::new();
    layer.setDevice(Some(renderer.device()));
    layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
    layer.setFramebufferOnly(false);
    layer.setContentsGravity(
        // SAFETY: `kCAGravityTopLeft` is a constant string that Core Animation defines and never frees.
        unsafe { kCAGravityTopLeft },
    );
    layer.setPresentsWithTransaction(true);
    layer
}
