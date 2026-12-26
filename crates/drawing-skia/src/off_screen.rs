#[cfg(any(feature = "vulkan", feature = "metal"))]
mod ganesh;
#[cfg(any(feature = "graphite-vulkan", feature = "graphite-metal"))]
mod graphite;

use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize, KeptImageCounts};
use geometry::Scale;
use skia_safe::{Color, Surface};

#[cfg(any(feature = "vulkan", feature = "metal"))]
use ganesh::EngineContext;
#[cfg(any(feature = "graphite-vulkan", feature = "graphite-metal"))]
use graphite::EngineContext;

use crate::frame_drawing::FrameDrawing;
#[cfg(feature = "vulkan-device")]
use crate::vulkan::CardChoice;
use crate::{BandLength, Image, ImageSize, LayerGroupDrawing};

/// Where the time of one frame drawn off the screen went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OffScreenFrameTimes {
    /// On the main thread: the canvas calls, and recording them for the graphics card.
    pub main_thread: Duration,
    /// Handing the frame to the graphics card and waiting until it has drawn it.
    pub graphics_card: Duration,
}

/// Draws display lists into a texture off the screen with the engine the build turns on.
///
/// The engine is Ganesh with the feature `vulkan` or `metal`, and Graphite with `graphite-vulkan` or
/// `graphite-metal`. It keeps its texture while frames are of one size.
pub struct OffScreenDrawing {
    surface: Option<(FrameSize, Surface)>,
    frame_drawing: FrameDrawing,
    engine: EngineContext,
}

impl std::fmt::Debug for OffScreenDrawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OffScreenDrawing")
            .field("engine", &Self::ENGINE)
            .field("device", &self.engine.device_name())
            .finish_non_exhaustive()
    }
}

impl OffScreenDrawing {
    /// The engine the build turned on.
    pub const ENGINE: &'static str = EngineContext::NAME;

    /// The engine's context on the Vulkan device `choice` picks.
    ///
    /// # Errors
    ///
    /// Returns what failed when Vulkan offers no device of the choice or Skia refuses it.
    #[cfg(feature = "vulkan-device")]
    pub fn new(choice: CardChoice) -> Result<Self, String> {
        Ok(Self {
            surface: None,
            frame_drawing: FrameDrawing::default(),
            engine: EngineContext::new(choice)?,
        })
    }

    /// The engine's context on Metal's default device.
    ///
    /// # Errors
    ///
    /// Returns what failed when Metal has no device or Skia refuses it.
    #[cfg(feature = "metal-device")]
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            surface: None,
            frame_drawing: FrameDrawing::of_the_platform(),
            engine: EngineContext::new()?,
        })
    }

    /// The device that draws, as its driver names it.
    #[must_use]
    pub fn device_name(&self) -> String {
        self.engine.device_name()
    }

    /// Draws the frames from now on straight through or from kept images. Until it is called they are drawn straight
    /// through. What is kept stays kept either way.
    pub const fn set_layer_group_drawing(&mut self, layer_group_drawing: LayerGroupDrawing) {
        self.frame_drawing
            .set_layer_group_drawing(layer_group_drawing);
    }

    /// Keeps each layer larger than the frame that is drawn from now on as bands of `band_length`, in place of the 256
    /// points a renderer starts with. A layer kept already keeps the bands it has.
    pub const fn set_band_length(&mut self, band_length: BandLength) {
        self.frame_drawing.set_band_length(band_length);
    }

    /// What the last frame did with its kept images, over all its stretches, and the bytes kept now, or none while
    /// frames are drawn straight through.
    #[must_use]
    pub fn kept_image_counts(&self) -> Option<KeptImageCounts> {
        self.frame_drawing.kept_image_counts()
    }

    /// How many bytes Skia holds on the graphics card now for the frames drawn so far: the frame's own texture, kept
    /// images, and the textures and buffers it keeps for the next frame.
    #[cfg(any(feature = "vulkan", feature = "metal"))]
    #[must_use]
    pub fn bytes_skia_holds(&mut self) -> usize {
        self.engine.bytes_held()
    }

    /// Draws `display_list` at `scale` into the texture, made again when `size` differs from the last frame's, and
    /// waits until the graphics card has drawn it.
    ///
    /// # Errors
    ///
    /// Returns what failed when Skia makes no texture of `size` or cannot hand the frame to the graphics card.
    pub fn draw(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        size: FrameSize,
    ) -> Result<OffScreenFrameTimes, String> {
        self.draw_stretches(std::slice::from_ref(display_list), scale, size)
    }

    /// Draws one frame as [`Self::draw`] does, given as the `stretches` of its display list between its platform view
    /// slots ([`DisplayList::split_at_slots`]), one over another into the one texture, as a host draws each onto a
    /// surface of its own.
    ///
    /// # Errors
    ///
    /// As [`Self::draw`].
    pub fn draw_stretches(
        &mut self,
        stretches: &[DisplayList],
        scale: Scale,
        size: FrameSize,
    ) -> Result<OffScreenFrameTimes, String> {
        let started = Instant::now();
        if self
            .surface
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != size)
        {
            let surface = self
                .engine
                .surface(&ImageSize::from(size).skia_info_of_premultiplied_rgba())
                .ok_or_else(|| {
                    format!("Skia made no texture of {} by {}", size.width, size.height)
                })?;
            self.surface = Some((size, surface));
        }
        let Some((_, surface)) = &mut self.surface else {
            return Err("no texture to draw into".to_owned());
        };
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        self.frame_drawing.start_frame_in_stretches(stretches.len());
        for stretch in stretches {
            self.frame_drawing.draw(canvas, stretch, scale);
        }
        self.engine.record(surface)?;
        let recorded = Instant::now();
        self.engine.submit_and_wait()?;
        Ok(OffScreenFrameTimes {
            main_thread: recorded - started,
            graphics_card: recorded.elapsed(),
        })
    }

    /// The pixels of the last frame drawn, read back from the graphics card.
    ///
    /// # Errors
    ///
    /// Returns what failed when no frame was drawn or Skia could not read it back.
    pub fn read_back(&mut self) -> Result<Image, String> {
        let Some((size, surface)) = &mut self.surface else {
            return Err("no frame was drawn".to_owned());
        };
        self.engine
            .read_back(surface, ImageSize::from(*size))
            .ok_or_else(|| "Skia could not read the frame back from the graphics card".to_owned())
    }
}
