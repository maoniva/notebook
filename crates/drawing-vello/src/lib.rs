//! Turns a display list into vello's drawing calls, in one place, and draws them onto one of two targets, each
//! behind the seam [`drawing::FrameRenderer`]: an [`Image`] in memory on the processor, with
//! [`ProcessorRenderer`], for tests and the hosts not yet on the graphics card; and, with the feature `metal`, a
//! [`GraphicsCardSurface`] of the graphics card, with [`GraphicsCardRenderer`], for the apps.

mod display_list_drawing;
#[cfg(feature = "metal")]
mod graphics_card;
mod image;
mod processor;

#[cfg(feature = "metal")]
pub use graphics_card::{
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, NotPresented,
    PreparationTimes, RendererPreparation,
};
pub use image::{Image, ImageSize};
pub use processor::ProcessorRenderer;
