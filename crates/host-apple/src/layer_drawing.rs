use drawing::{DisplayList, FrameRenderer, FrameSize};
use drawing_skia::{GraphicsCardRenderer, Image, MetalTexture, NotDrawn};
use geometry::Scale;
use host_contract::Frame;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CGSize;
use objc2_metal::{MTLCommandBuffer, MTLCommandQueue, MTLDrawable, MTLPixelFormat};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer, CATransaction, kCAGravityTopLeft};

type Drawable = Retained<ProtocolObject<dyn CAMetalDrawable>>;

/// The app's frames drawn on the graphics card with Skia onto a `CAMetalLayer` that presents with Core Animation's
/// transaction.
///
/// A frame drawn in a scroll view's layout pass reaches the screen with the same commit as the scroll view's move,
/// as the iOS prototype drew (ADR 0010). Skia draws onto the texture of the layer's next drawable and hands its
/// commands to the command queue; Skia never sees the drawable's presenting, so this commits a command buffer after
/// them, waits until it is scheduled and presents the drawable inside the transaction.
pub struct LayerDrawing {
    renderer: GraphicsCardRenderer,
    layer: Retained<CAMetalLayer>,
    over_selection: Option<Retained<CAMetalLayer>>,
    frames_readable: bool,
    last_frame: Option<Image>,
}

/// Why a frame did not reach a layer, which keeps the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The layer gave no drawable, as when its size is zero or none came within its timeout.
    NoDrawable,
    /// Skia did not draw the frame.
    NotDrawn(NotDrawn),
    /// The command queue gave no command buffer to present after.
    NoCommandBuffer,
}

impl NotPresented {
    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoDrawable => "reason=no_drawable".to_owned(),
            Self::NotDrawn(not_drawn) => not_drawn.reason().to_owned(),
            Self::NoCommandBuffer => "reason=no_command_buffer".to_owned(),
        }
    }
}

impl std::fmt::Debug for LayerDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LayerDrawing")
            .field("renderer", &self.renderer)
            .field("frames_readable", &self.frames_readable)
            .finish_non_exhaustive()
    }
}

impl LayerDrawing {
    /// Draws with `renderer` onto a new layer, opaque, presenting with the transaction, and keeping its frames at
    /// its top left while its size changes.
    #[must_use]
    pub fn new(renderer: GraphicsCardRenderer) -> Self {
        let layer = presenting_layer(&renderer);
        layer.setOpaque(true);
        Self {
            renderer,
            layer,
            over_selection: None,
            frames_readable: false,
            last_frame: None,
        }
    }

    /// Adds a second layer, see-through, onto which each frame's [`Frame::over_selection`] is drawn from now on, for
    /// a host that lays views of its own over the first layer and the second over them. It shows only while a frame
    /// gives something to go over the selection, and is presented with the same commit as the first.
    pub fn add_layer_over_selection(&mut self) -> &CAMetalLayer {
        let layer = presenting_layer(&self.renderer);
        layer.setOpaque(false);
        layer.setHidden(true);
        self.over_selection.insert(layer)
    }

    /// The layer frames are drawn onto, for a view to hold.
    #[must_use]
    pub fn layer(&self) -> &CAMetalLayer {
        &self.layer
    }

    /// The layer what goes over the selection is drawn onto, once [`Self::add_layer_over_selection`] has added it.
    #[must_use]
    pub fn layer_over_selection(&self) -> Option<&CAMetalLayer> {
        self.over_selection.as_deref()
    }

    /// Draws `frame` onto the layer at `size` device pixels, and what it gives to go over the selection onto the
    /// second layer when there is one, and presents both with the commit that follows. The second layer is hidden,
    /// and drawn nothing, while the frame gives nothing to go over the selection.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach a layer, which keeps the last frame.
    pub fn draw(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = self.draw_and_present(frame, size);
        CATransaction::commit();
        presented
    }

    fn draw_and_present(&mut self, frame: &Frame, size: FrameSize) -> Result<(), NotPresented> {
        let mut drawables = Vec::with_capacity(2);
        fit_layer(&self.layer, frame.scale, size);
        let (drawable, mut texture) = next_texture(&self.layer)?;
        texture.keep_readable(self.frames_readable);
        self.draw_onto(&frame.display_list, frame.scale, &mut texture)?;
        drawables.push(drawable);
        let nothing_over = frame.over_selection.items().is_empty();
        if let Some(over) = self.over_selection.clone()
            && !nothing_over
        {
            fit_layer(&over, frame.scale, size);
            let (drawable, mut texture) = next_texture(&over)?;
            self.draw_onto(&frame.over_selection, frame.scale, &mut texture)?;
            drawables.push(drawable);
        }
        self.present(&drawables)?;
        if let Some(over) = &self.over_selection {
            over.setHidden(nothing_over);
        }
        if self.frames_readable {
            self.last_frame = texture.drawn_image().cloned();
        }
        Ok(())
    }

    fn draw_onto(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        texture: &mut MetalTexture,
    ) -> Result<(), NotPresented> {
        self.renderer
            .draw_frame(display_list, scale, texture)
            .map_err(NotPresented::NotDrawn)
    }

    fn present(&self, drawables: &[Drawable]) -> Result<(), NotPresented> {
        let command_buffer = self
            .renderer
            .command_queue()
            .commandBuffer()
            .ok_or(NotPresented::NoCommandBuffer)?;
        command_buffer.commit();
        command_buffer.waitUntilScheduled();
        for drawable in drawables {
            drawable.present();
        }
        Ok(())
    }

    /// Keeps a copy of each frame presented from now on, for [`Self::last_frame`], as a driven window does.
    pub const fn keep_frames_readable(&mut self) {
        self.frames_readable = true;
    }

    /// The pixels of the last frame presented, read back from the graphics card, once frames are kept readable.
    #[must_use]
    pub fn last_frame(&self) -> Option<Image> {
        self.last_frame.clone()
    }
}

fn next_texture(layer: &CAMetalLayer) -> Result<(Drawable, MetalTexture), NotPresented> {
    let drawable = layer.nextDrawable().ok_or(NotPresented::NoDrawable)?;
    let texture = MetalTexture::new(drawable.texture());
    Ok((drawable, texture))
}

fn fit_layer(layer: &CAMetalLayer, scale: Scale, size: FrameSize) {
    layer.setContentsScale(f64::from(scale.0));
    layer.setDrawableSize(CGSize::new(
        f64::from(size.width.max(1)),
        f64::from(size.height.max(1)),
    ));
}

fn presenting_layer(renderer: &GraphicsCardRenderer) -> Retained<CAMetalLayer> {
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
