//! Drawing a display list into a texture off the screen with the engine the build turns on, Ganesh or Graphite,
//! timing the main thread and the graphics card apart: the drawing of the Graphite comparison
//! (`docs/open-questions/0013-graphite.md`).

#[cfg(any(feature = "vulkan", feature = "metal"))]
mod ganesh;
#[cfg(any(feature = "graphite-vulkan", feature = "graphite-metal"))]
mod graphite;

use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize};
use geometry::Scale;
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, Surface};

#[cfg(any(feature = "vulkan", feature = "metal"))]
use ganesh::EngineContext;
#[cfg(any(feature = "graphite-vulkan", feature = "graphite-metal"))]
use graphite::EngineContext;

use crate::display_list_drawing::draw_display_list;
use crate::typefaces::Typefaces;
#[cfg(feature = "vulkan-device")]
use crate::vulkan::CardChoice;
use crate::{Image, ImageSize};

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
    typefaces: Typefaces,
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
            typefaces: Typefaces::default(),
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
            typefaces: Typefaces::of_the_platform(),
            engine: EngineContext::new()?,
        })
    }

    /// The device that draws, as its driver names it.
    #[must_use]
    pub fn device_name(&self) -> String {
        self.engine.device_name()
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
        let started = Instant::now();
        if self
            .surface
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != size)
        {
            let surface = self.engine.surface(&rgba_info(size)).ok_or_else(|| {
                format!("Skia made no texture of {} by {}", size.width, size.height)
            })?;
            self.surface = Some((size, surface));
        }
        let Some((_, surface)) = &mut self.surface else {
            return Err("no texture to draw into".to_owned());
        };
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        draw_display_list(canvas, &mut self.typefaces, display_list, scale);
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
        let mut image = Image::blank(ImageSize::from(*size));
        if self
            .engine
            .read_pixels(surface, &rgba_info(*size), &mut image)
        {
            Ok(image)
        } else {
            Err("Skia could not read the frame back from the graphics card".to_owned())
        }
    }
}

fn rgba_info(size: FrameSize) -> ImageInfo {
    ImageInfo::new(
        (i32::from(size.width), i32::from(size.height)),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    )
}
