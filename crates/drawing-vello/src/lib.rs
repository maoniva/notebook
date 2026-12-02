//! Turns a display list into vello's drawing calls, in one place, and draws them onto one of two targets, each
//! behind the seam [`drawing::FrameRenderer`]: an [`Image`] in memory on the processor, with
//! [`ProcessorRenderer`], for tests; and a [`GraphicsCardSurface`] of the
//! graphics card, with [`GraphicsCardRenderer`], for the apps. The graphics card target is built only with the
//! feature `metal` or `vulkan`, which names the graphics library it draws through.

mod display_list_drawing;
mod emjc;
#[cfg(feature = "graphics-card")]
mod graphics_card;
mod image;
mod processor;
mod sbix;

#[cfg(feature = "graphics-card")]
pub use graphics_card::{
    Adapter, GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, KeptPipelines,
    NotPresented, PreparationSettings, PreparationTimes, RendererPreparation,
};
pub use image::{Image, ImageSize};
pub use processor::ProcessorRenderer;
