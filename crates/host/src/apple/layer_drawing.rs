use std::ffi::c_void;
use std::ptr::NonNull;

use drawing::{FrameRenderer, FrameSize};
use drawing_vello::{
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, Image, NotPresented,
};
use host_contract::Frame;
use objc2::rc::Retained;
use objc2_quartz_core::{CAMetalLayer, CATransaction, kCAGravityTopLeft};

const FIRST_SURFACE_SIZE: FrameSize = FrameSize {
    width: 1,
    height: 1,
};

/// The app's frames drawn on the graphics card onto a `CAMetalLayer` that presents with Core Animation's transaction.
///
/// A frame drawn in a scroll view's layout pass reaches the screen with the same commit as the scroll view's move,
/// as the iOS prototype drew (ADR 0010).
pub struct LayerDrawing {
    renderer: GraphicsCardRenderer,
    surface: GraphicsCardSurface,
    layer: Retained<CAMetalLayer>,
}

impl std::fmt::Debug for LayerDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LayerDrawing")
            .field("renderer", &self.renderer)
            .field("surface", &self.surface)
            .finish_non_exhaustive()
    }
}

impl LayerDrawing {
    /// Draws with `renderer` onto a new layer, opaque, presenting with the transaction, and keeping its frames at
    /// its top left while its size changes.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when the graphics card cannot draw onto the layer.
    pub fn new(renderer: GraphicsCardRenderer) -> Result<Self, GraphicsCardUnavailable> {
        let layer = CAMetalLayer::new();
        layer.setContentsGravity(
            // SAFETY: `kCAGravityTopLeft` is a constant string that Core Animation defines and never frees.
            unsafe { kCAGravityTopLeft },
        );
        layer.setOpaque(true);
        layer.setPresentsWithTransaction(true);
        let layer_pointer: NonNull<c_void> = NonNull::from(&*layer).cast();
        // SAFETY: the pointer is to a CAMetalLayer, which this value keeps alive in its field `layer`, declared
        // after `surface` and so dropped after it; the surface is used only through this value, which holds a
        // Core Animation layer and so stays on the main thread.
        let surface =
            unsafe { renderer.surface_on_core_animation_layer(layer_pointer, FIRST_SURFACE_SIZE) }?;
        Ok(Self {
            renderer,
            surface,
            layer,
        })
    }

    /// The layer frames are drawn onto, for a view to hold.
    pub fn layer(&self) -> &CAMetalLayer {
        &self.layer
    }

    /// Draws `frame` onto the layer at `size` device pixels, and presents it with the commit that follows.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the layer, which keeps the last frame.
    pub fn draw(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setContentsScale(f64::from(frame.scale.0));
        let drawn = self
            .renderer
            .draw_frame(&frame.display_list, frame.scale, &mut self.surface);
        CATransaction::commit();
        drawn
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`], as a driven window does.
    pub fn keep_frames_readable(&mut self) {
        self.surface.keep_frames_readable();
    }

    /// The pixels of the last frame presented, read back from the graphics card, once frames are kept readable.
    pub fn last_frame(&self) -> Option<Image> {
        self.surface.read_last_frame()
    }
}
