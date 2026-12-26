use std::collections::VecDeque;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameRenderer, FrameSize};
use drawing_skia::{DrawnFrame, GraphicsCardRenderer, Image, MetalTexture, NotDrawn, TextureLike};
use geometry::Scale;
use host_contract::Frame;
use host_shared::{FrameLog, FramesDrawnBy, GraphicsCardPreparation};

use crate::warm_up_thread::WarmUpThread;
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
    /// How many frames were given up, each presented before every frame of `finished`.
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

/// How [`LayerDrawing::draw`] drew a frame it presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnInStretches {
    /// How many stretches of the frame's display list were drawn, each onto a layer of its own.
    pub stretches: usize,
    /// How long splitting the display list into them took.
    pub splitting: Duration,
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
    last_frame: Option<LastFrame>,
    awaiting_the_graphics_card: VecDeque<(f64, CommandBuffer)>,
    frames_lost: u32,
    warm_up_thread: Option<WarmUpThread>,
    warm_up_view_readying: Option<WarmUpViewReadying>,
}

struct WarmUpViewReadying {
    number: usize,
    display_list: DisplayList,
    scale: Scale,
    size: FrameSize,
    place_on_the_thread: usize,
}

/// What a warm-up step of [`LayerDrawing::warm_up_step`] did.
#[derive(Debug)]
pub struct WarmUpStep {
    /// The view drawn on the calling thread, or `None` when none was readied yet.
    pub drawn: Option<WarmUpViewDrawn>,
    /// Whether the warm-up is over: the app gave no more views and every view it gave was drawn.
    pub ended: bool,
}

/// A warm-up view drawn on the calling thread by [`LayerDrawing::warm_up_step`].
#[derive(Debug)]
pub struct WarmUpViewDrawn {
    /// The view's number, as the app gave it.
    pub number: usize,
    /// How long drawing it took on the calling thread.
    pub took: Result<Duration, NotPresented>,
    /// Whether the other thread drew it first. When it did not, the calling thread compiled what the view needs.
    pub drawn_on_its_own_thread: bool,
}

impl WarmUpStep {
    /// Writes the step to `frame_log`: a line `warm-up drawn` for a view drawn, after a line `warm-up not readied`
    /// when the other thread did not draw it first, and a line `warm-up ended` when the warm-up is over.
    pub fn write_to(&self, frame_log: &FrameLog) {
        if let Some(drawn) = &self.drawn {
            if !drawn.drawn_on_its_own_thread {
                frame_log.happening("warm-up not readied", &format!("number={}", drawn.number));
            }
            frame_log.warm_up_drawn(
                drawn.number,
                drawn.took.as_ref().copied().map_err(NotPresented::reason),
                None,
            );
        }
        if self.ended {
            frame_log.happening("warm-up ended", "");
        }
    }
}

/// Why a frame did not reach a layer, which keeps the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The layer gave no drawable within its timeout. Its drawable size is never zero, since it is fitted to at least
    /// one pixel each way.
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
            warm_up_thread: None,
            warm_up_view_readying: None,
        }
    }

    /// Adds a second layer, see-through, onto which the stretches of each frame's display list after its slot for the
    /// platform's selection views are drawn from now on, for a host that lays those views over the first layer and the
    /// second over them. It shows only while a frame draws something after that slot, and is presented with the same
    /// commit as the first.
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

    /// Draws `frame` onto the layer at `size` device pixels, and the stretches after its slot for the platform's
    /// selection views onto the second layer when there is one, and presents both with the commit that follows. The
    /// second layer is hidden, and drawn nothing, while the frame draws nothing after that slot. Gives how many
    /// stretches it drew.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented`] when the frame did not reach a layer, which keeps the last frame.
    pub fn draw(
        &mut self,
        frame: &Frame,
        size: FrameSize,
    ) -> Result<DrawnInStretches, NotPresented> {
        let started_s = CACurrentMediaTime();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let presented = self.draw_and_present(frame, size);
        CATransaction::commit();
        let (command_buffer, drawn) = presented?;
        if self.awaiting_the_graphics_card.len() == FRAMES_AWAITING_THE_GRAPHICS_CARD {
            self.awaiting_the_graphics_card.pop_front();
            self.frames_lost += 1;
        }
        self.awaiting_the_graphics_card
            .push_back((started_s, command_buffer));
        Ok(drawn)
    }

    /// The frames presented whose commands the graphics card has finished since this was last asked, in the order
    /// they were presented, and how many were lost meanwhile. Of frames the graphics card has not finished, the last
    /// 8 are kept to be reported later, and an older one is lost, as is one the graphics card failed.
    ///
    /// Every frame lost was presented before every frame finished: a frame the graphics card failed after one it
    /// finished waits for the next report, so that each drawing time can be matched to its frame by order alone.
    pub fn finished_frames(&mut self) -> FinishedFrames {
        let mut finished = Vec::new();
        while let Some((started_s, command_buffer)) = self.awaiting_the_graphics_card.front() {
            let status = command_buffer.status();
            if status == MTLCommandBufferStatus::Error && !finished.is_empty() {
                break;
            }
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

    /// Waits until the graphics card has finished every frame presented, and gives them, as
    /// [`Self::finished_frames`] does, so that a program that ends reports its last frames too.
    pub fn wait_for_the_graphics_card(&mut self) -> FinishedFrames {
        for (_, command_buffer) in &self.awaiting_the_graphics_card {
            command_buffer.waitUntilCompleted();
        }
        self.finished_frames()
    }

    /// Warms the renderer up with `display_list` at `scale`, as the layer's drawable of `size` device pixels would
    /// show it, off the screen, so that the graphics card's pipelines a frame showing it needs are compiled before
    /// it, and gives how long it took on the main thread.
    ///
    /// # Errors
    ///
    /// Returns [`NotPresented::NotDrawn`] when the device made no texture or Skia did not draw it.
    pub fn warm_up(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Result<Duration, NotPresented> {
        let started = Instant::now();
        let like_the_layer = TextureLike {
            size,
            pixel_format: self.layer.pixelFormat(),
        };
        self.renderer
            .warm_up_like(display_list, scale, like_the_layer)
            .map_err(NotPresented::NotDrawn)?;
        Ok(started.elapsed())
    }

    /// Takes a warm-up step, which compiles nothing on the calling thread after an install: a renderer of its own on a
    /// thread of its own first draws each view, so that Metal compiles its programs there and keeps them in its
    /// cache, and only then does the calling thread draw it, as [`Self::warm_up`] does, finding them there.
    ///
    /// While the other thread is readying the last view given, the step draws nothing and asks for no view.
    /// Otherwise the step draws that view, if any, asks `next_view` for the next, at `scale` on a drawable of `size`
    /// device pixels, and gives it to the other thread, which ends once the app has no more views. The first step's
    /// `readied` is kept for the whole warm-up and called, on any thread, once each view is readied; later steps'
    /// are dropped.
    pub fn warm_up_step(
        &mut self,
        next_view: impl FnOnce() -> Option<(usize, DisplayList)>,
        scale: Scale,
        size: FrameSize,
        readied: impl Fn() + Send + Sync + 'static,
    ) -> WarmUpStep {
        let drawn = match self.warm_up_view_readying.take() {
            Some(view) => {
                let Some(drawn_on_its_own_thread) = self.drawn_on_its_own_thread(&view) else {
                    self.warm_up_view_readying = Some(view);
                    return WarmUpStep {
                        drawn: None,
                        ended: false,
                    };
                };
                Some(WarmUpViewDrawn {
                    number: view.number,
                    took: self.warm_up(&view.display_list, view.scale, view.size),
                    drawn_on_its_own_thread,
                })
            }
            None => None,
        };
        let Some((number, display_list)) = next_view() else {
            self.warm_up_thread = None;
            return WarmUpStep { drawn, ended: true };
        };
        let like_the_layer = TextureLike {
            size,
            pixel_format: self.layer.pixelFormat(),
        };
        let place_on_the_thread = self
            .warm_up_thread
            .get_or_insert_with(|| WarmUpThread::start(readied))
            .ready(display_list.clone(), scale, like_the_layer);
        self.warm_up_view_readying = Some(WarmUpViewReadying {
            number,
            display_list,
            scale,
            size,
            place_on_the_thread,
        });
        WarmUpStep {
            drawn,
            ended: false,
        }
    }

    fn drawn_on_its_own_thread(&self, view: &WarmUpViewReadying) -> Option<bool> {
        self.warm_up_thread.as_ref().map_or(Some(false), |thread| {
            thread.drawn_there(view.place_on_the_thread)
        })
    }

    fn draw_and_present(
        &mut self,
        frame: &Frame,
        size: FrameSize,
    ) -> Result<(CommandBuffer, DrawnInStretches), NotPresented> {
        let mut drawables = Vec::with_capacity(2);
        fit_layer(&self.layer, frame.scale, size);
        let (drawable, mut texture) = next_texture(&self.layer)?;
        texture.keep_readable(self.frames_readable);
        let splitting_started = Instant::now();
        let around_selection = self.around_selection(&frame.display_list);
        let splitting = splitting_started.elapsed();
        let (under_selection, over_selection) = around_selection
            .as_ref()
            .map_or((&frame.display_list, None), |(under, over)| {
                (under, Some(over))
            });
        let nothing_over = over_selection.is_none_or(|over| over.items().is_empty());
        let stretches = if nothing_over { 1 } else { 2 };
        self.renderer.start_frame_in_stretches(stretches);
        self.draw_onto(under_selection, frame.scale, &mut texture)?;
        drawables.push(drawable);
        if let Some(over) = self.over_selection.clone()
            && let Some(over_selection) = over_selection
            && !nothing_over
        {
            fit_layer(&over, frame.scale, size);
            let (drawable, mut texture) = next_texture(&over)?;
            self.draw_onto(over_selection, frame.scale, &mut texture)?;
            drawables.push(drawable);
        }
        let command_buffer = self.present(&drawables)?;
        if let Some(over) = &self.over_selection {
            over.setHidden(nothing_over);
        }
        if self.frames_readable {
            self.last_frame = texture.take_drawn_frame().map(LastFrame::Unread);
        }
        let drawn = DrawnInStretches {
            stretches: drawables.len(),
            splitting,
        };
        Ok((command_buffer, drawn))
    }

    fn around_selection(&self, display_list: &DisplayList) -> Option<(DisplayList, DisplayList)> {
        self.over_selection.as_ref()?;
        display_list.split_at_slots().around_selection_views()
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

    /// Keeps a copy of each frame presented from now on on the graphics card, for [`Self::last_frame`], as a driven
    /// window does. Drawing and presenting a frame does not wait for the graphics card to finish it.
    pub const fn keep_frames_readable(&mut self) {
        self.frames_readable = true;
    }

    /// The pixels of the last frame presented, once frames are kept readable: read back from the graphics card the
    /// first time they are asked for, waiting for it to finish drawing the frame. A frame that cannot be read is kept,
    /// to be read when next asked for.
    pub fn last_frame(&mut self) -> Option<Image> {
        let image = match self.last_frame.take()? {
            LastFrame::Unread(drawn_frame) => {
                let Some(image) = self.renderer.read_back(&drawn_frame) else {
                    self.last_frame = Some(LastFrame::Unread(drawn_frame));
                    return None;
                };
                image
            }
            LastFrame::Read(image) => image,
        };
        self.last_frame = Some(LastFrame::Read(image.clone()));
        Some(image)
    }
}

enum LastFrame {
    Unread(DrawnFrame),
    Read(Image),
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

/// Writes to `frame_log` that `renderer` is ready, with the time it took and whether it draws on the software driver.
pub fn note_graphics_card_ready(frame_log: &FrameLog, renderer: &GraphicsCardRenderer) {
    let times = renderer.preparation_times();
    frame_log.graphics_card_ready(
        GraphicsCardPreparation {
            drawn_by: FramesDrawnBy::adapter(renderer.adapter().is_software_driver),
            device: times.device,
            renderer: times.context,
        },
        "",
    );
}
