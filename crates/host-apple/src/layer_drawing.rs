use std::collections::VecDeque;
use std::time::{Duration, Instant};

use drawing::Colour;
use drawing::{DisplayList, FontData, FrameRenderer, FrameSize};
use drawing_skia::{
    GraphicsCardRenderer, Image, KeptImage, MetalTexture, NotDrawn, PlacedImage,
    WARM_UP_FRAME_SIZE, warm_up_frame,
};
use geometry::Scale;
use host_contract::Frame;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::CGSize;
use objc2_metal::{
    MTLCommandBuffer, MTLCommandBufferStatus, MTLCommandQueue, MTLDrawable, MTLPixelFormat,
};
use objc2_quartz_core::{
    CACurrentMediaTime, CAMetalDrawable, CAMetalLayer, CATransaction, kCAGravityTopLeft,
};

type Drawable = Retained<ProtocolObject<dyn CAMetalDrawable>>;
type CommandBuffer = Retained<ProtocolObject<dyn MTLCommandBuffer>>;

const FRAMES_AWAITING_THE_GRAPHICS_CARD: usize = 8;

/// The frames presented whose commands the graphics card finished since last asked, and how many it will never
/// report: more were waiting than are kept, or the graphics card failed them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FinishedFrames {
    /// The frames finished, in the order they were presented.
    pub finished: Vec<FinishedFrame>,
    /// How many frames were given up.
    pub lost: u32,
}

/// A frame presented whose commands the graphics card has finished.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishedFrame {
    /// How long its drawing took, the main thread and the graphics card together: from the start of drawing it on
    /// the main thread to the graphics card finishing its commands.
    pub drawing: Duration,
    /// When the graphics card finished, in seconds of the host's clock, as `CACurrentMediaTime` gives it.
    pub finished_at_s: f64,
}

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
    awaiting_the_graphics_card: VecDeque<(f64, CommandBuffer)>,
    frames_lost: u32,
    waits_for_the_graphics_card: bool,
}

/// Images kept on the graphics card, composed into one frame in place of a frame of the app's.
#[derive(Clone, Copy, Debug)]
pub struct ComposedImages<'a> {
    /// Each image, with where its left edge lies.
    pub placed: &'a [PlacedImage<'a>],
    /// What fills the frame where no image lies.
    pub background: Colour,
    /// The scale the frame is presented at.
    pub scale: Scale,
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
            awaiting_the_graphics_card: VecDeque::new(),
            frames_lost: 0,
            waits_for_the_graphics_card: false,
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
        let started_s = CACurrentMediaTime();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = self.draw_and_present(frame, size);
        CATransaction::commit();
        let command_buffer = presented?;
        self.await_the_graphics_card(started_s, command_buffer);
        Ok(())
    }

    /// Draws each kept image of `composed` onto the layer at `size` device pixels, over its background, with its left
    /// edge at its place in device pixels, and presents it with the commit that follows, in place of a frame of the app's, as a
    /// measurement of composing frame layers.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the images did not reach the layer, which keeps the last frame.
    pub fn draw_kept_images(
        &mut self,
        composed: &ComposedImages<'_>,
        size: FrameSize,
    ) -> Result<(), NotPresented> {
        let started_s = CACurrentMediaTime();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = self.compose_and_present(composed, size);
        CATransaction::commit();
        self.await_the_graphics_card(started_s, presented?);
        Ok(())
    }

    /// Draws `frame`'s display list onto an image the renderer keeps on the graphics card, at `size` device pixels,
    /// for [`Self::draw_kept_images`], or gives none when Skia makes no surface for it.
    pub fn keep_image(&mut self, frame: &Frame, size: FrameSize) -> Option<KeptImage> {
        self.renderer
            .keep_image(&frame.display_list, frame.scale, size)
    }

    /// Has each frame presented from now on wait on the main thread for the graphics card to finish it, or stops,
    /// to measure the drawing with nothing of the next frame beside it.
    pub const fn wait_for_the_graphics_card(&mut self, waits: bool) {
        self.waits_for_the_graphics_card = waits;
    }

    fn compose_and_present(
        &mut self,
        composed: &ComposedImages<'_>,
        size: FrameSize,
    ) -> Result<CommandBuffer, NotPresented> {
        fit_layer(&self.layer, composed.scale, size);
        let (drawable, texture) = next_texture(&self.layer)?;
        self.renderer
            .draw_kept_images(composed.placed, composed.background, &texture)
            .map_err(NotPresented::NotDrawn)?;
        if let Some(over) = &self.over_selection {
            over.setHidden(true);
        }
        self.present(&[drawable])
    }

    fn await_the_graphics_card(&mut self, started_s: f64, command_buffer: CommandBuffer) {
        if self.waits_for_the_graphics_card {
            command_buffer.waitUntilCompleted();
        }
        if self.awaiting_the_graphics_card.len() == FRAMES_AWAITING_THE_GRAPHICS_CARD {
            self.awaiting_the_graphics_card.pop_front();
            self.frames_lost += 1;
        }
        self.awaiting_the_graphics_card
            .push_back((started_s, command_buffer));
    }

    /// The frames presented whose commands the graphics card has finished since this was last asked, in the order
    /// they were presented, and how many were lost meanwhile. Of frames the graphics card has not finished, the last
    /// 8 are kept to be reported later, and an older one is lost, as is one the graphics card failed.
    pub fn finished_frames(&mut self) -> FinishedFrames {
        let mut finished = Vec::new();
        while let Some((started_s, command_buffer)) = self.awaiting_the_graphics_card.front() {
            let status = command_buffer.status();
            if status == MTLCommandBufferStatus::Completed {
                let finished_at_s = command_buffer.GPUEndTime();
                finished.push(FinishedFrame {
                    drawing: Duration::try_from_secs_f64(finished_at_s - started_s)
                        .unwrap_or_default(),
                    finished_at_s,
                });
            } else if status == MTLCommandBufferStatus::Error {
                self.frames_lost += 1;
            } else {
                break;
            }
            self.awaiting_the_graphics_card.pop_front();
        }
        FinishedFrames {
            finished,
            lost: std::mem::take(&mut self.frames_lost),
        }
    }

    /// Draws the warm-up frame of `fonts` onto a texture off the screen, so that the graphics card's pipelines for
    /// every kind of display item are compiled before the first frame, and gives how long it took on the main
    /// thread.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented::NotDrawn`] when the device made no texture or Skia did not draw the frame.
    pub fn draw_warm_up_frame(&mut self, fonts: &[FontData]) -> Result<Duration, NotPresented> {
        let started = Instant::now();
        let mut texture = self
            .renderer
            .off_screen_texture(WARM_UP_FRAME_SIZE)
            .ok_or(NotPresented::NotDrawn(NotDrawn::TextureNotDrawable))?;
        self.renderer
            .draw_frame(&warm_up_frame(fonts), Scale(1.0), &mut texture)
            .map_err(NotPresented::NotDrawn)?;
        Ok(started.elapsed())
    }

    fn draw_and_present(
        &mut self,
        frame: &Frame,
        size: FrameSize,
    ) -> Result<CommandBuffer, NotPresented> {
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
        let command_buffer = self.present(&drawables)?;
        if let Some(over) = &self.over_selection {
            over.setHidden(nothing_over);
        }
        if self.frames_readable {
            self.last_frame = texture.drawn_image().cloned();
        }
        Ok(command_buffer)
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

    fn present(&self, drawables: &[Drawable]) -> Result<CommandBuffer, NotPresented> {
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
        Ok(command_buffer)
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
