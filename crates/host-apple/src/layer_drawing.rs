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
    over_selection: Option<LayerOverSelection>,
}

struct LayerOverSelection {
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
        let layer = presenting_layer();
        layer.setOpaque(true);
        // SAFETY: the layer is kept alive in the field `layer`, declared after `surface` and so dropped after it; the
        // surface is used only through this value, which holds a Core Animation layer and so stays on the main thread.
        let surface = unsafe { surface_on(&renderer, &layer) }?;
        Ok(Self {
            renderer,
            surface,
            layer,
            over_selection: None,
        })
    }

    /// Adds a second layer, see-through, onto which each frame's [`Frame::over_selection`] is drawn from now on, for
    /// a host that lays views of its own over the first layer and the second over them. It shows only while a frame
    /// gives something to go over the selection, and is presented with the same commit as the first.
    ///
    /// # Errors
    ///
    /// Returns [`GraphicsCardUnavailable`] when the graphics card cannot draw onto the layer.
    pub fn add_layer_over_selection(&mut self) -> Result<&CAMetalLayer, GraphicsCardUnavailable> {
        let layer = presenting_layer();
        layer.setOpaque(false);
        layer.setHidden(true);
        // SAFETY: the layer is kept alive beside the surface in `LayerOverSelection`, declared after it and so
        // dropped after it; the surface is used only through this value, on the main thread.
        let surface = unsafe { surface_on(&self.renderer, &layer) }?.see_through();
        let added = self
            .over_selection
            .insert(LayerOverSelection { surface, layer });
        Ok(&added.layer)
    }

    /// The layer frames are drawn onto, for a view to hold.
    pub fn layer(&self) -> &CAMetalLayer {
        &self.layer
    }

    /// The layer what goes over the selection is drawn onto, once [`Self::add_layer_over_selection`] has added it.
    pub fn layer_over_selection(&self) -> Option<&CAMetalLayer> {
        self.over_selection.as_ref().map(|over| &*over.layer)
    }

    /// Draws `frame` onto the layer at `size` device pixels, and what it gives to go over the selection onto the
    /// second layer when there is one, and presents both with the commit that follows. The second layer is hidden,
    /// and drawn nothing, while the frame gives nothing to go over the selection.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach a layer, which keeps the last frame.
    pub fn draw(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.layer.setContentsScale(f64::from(frame.scale.0));
        let drawn = self
            .renderer
            .draw_frame(&frame.display_list, frame.scale, &mut self.surface)
            .and_then(|()| self.draw_over_selection(frame, size));
        CATransaction::commit();
        drawn
    }

    fn draw_over_selection(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        let Some(over) = self.over_selection.as_mut() else {
            return Ok(());
        };
        let nothing_over = frame.over_selection.items().is_empty();
        over.layer.setHidden(nothing_over);
        if nothing_over {
            return Ok(());
        }
        over.surface.set_size(size);
        over.layer.setContentsScale(f64::from(frame.scale.0));
        self.renderer
            .draw_frame(&frame.over_selection, frame.scale, &mut over.surface)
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

fn presenting_layer() -> Retained<CAMetalLayer> {
    let layer = CAMetalLayer::new();
    layer.setContentsGravity(
        // SAFETY: `kCAGravityTopLeft` is a constant string that Core Animation defines and never frees.
        unsafe { kCAGravityTopLeft },
    );
    layer.setPresentsWithTransaction(true);
    layer
}

unsafe fn surface_on(
    renderer: &GraphicsCardRenderer,
    layer: &CAMetalLayer,
) -> Result<GraphicsCardSurface, GraphicsCardUnavailable> {
    let layer_pointer: NonNull<c_void> = NonNull::from(layer).cast();
    // SAFETY: the pointer is to a CAMetalLayer, which the caller keeps alive as long as the surface, on the main
    // thread.
    unsafe { renderer.surface_on_core_animation_layer(layer_pointer, FIRST_SURFACE_SIZE) }
}

#[cfg(feature = "measuring")]
impl LayerDrawing {
    /// Draws `frame`'s display list into a new kept texture of `size` device pixels, for measuring.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the renderer refused the display list.
    pub fn keep_texture_of(
        &mut self,
        frame: &Frame,
        size: FrameSize,
    ) -> Result<drawing_vello::measuring::KeptTexture, NotPresented> {
        self.renderer
            .draw_into_kept_texture(&frame.display_list, frame.scale, size)
    }

    /// Composes `placed`, each a kept texture with how far right its left edge goes in device pixels, onto the layer
    /// at `size` device pixels and presents it with the commit that follows, with the layer over the selection
    /// hidden, for measuring.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach the layer.
    pub fn compose_kept_textures(
        &mut self,
        placed: &[(&drawing_vello::measuring::KeptTexture, f64)],
        size: FrameSize,
    ) -> Result<(), NotPresented> {
        self.surface.set_size(size);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if let Some(over) = self.over_selection.as_ref() {
            over.layer.setHidden(true);
        }
        let composed = self
            .renderer
            .compose_kept_textures(placed, &mut self.surface);
        CATransaction::commit();
        composed
    }
}
