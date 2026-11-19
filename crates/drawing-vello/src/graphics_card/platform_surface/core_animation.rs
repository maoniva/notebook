use std::ffi::c_void;
use std::ptr::NonNull;

use drawing::FrameSize;

use crate::graphics_card::{
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, unavailable,
};

impl GraphicsCardRenderer {
    /// Makes a surface of `size` device pixels that draws into a `CAMetalLayer` of Core Animation's: the one part of
    /// the renderer that only Apple's platforms have. The layer decides whether a frame presented reaches the screen
    /// at once or with the commit of the platform's transaction that follows.
    ///
    /// # Safety
    ///
    /// `layer` must point to a `CAMetalLayer` that lives as long as the surface, and the surface must be used on the
    /// main thread only.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when the graphics library cannot draw into the layer.
    pub unsafe fn surface_on_core_animation_layer(
        &self,
        layer: NonNull<c_void>,
        size: FrameSize,
    ) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
        let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer.as_ptr());
        // SAFETY: the caller promises that `layer` is a CAMetalLayer that outlives the surface, which is what
        // `CoreAnimationLayer` asks of the pointer it is given.
        let surface =
            unsafe { self.instance.create_surface_unsafe(target) }.map_err(unavailable)?;
        Ok(GraphicsCardSurface::on_platform(
            surface,
            &self.device,
            size,
        ))
    }
}
