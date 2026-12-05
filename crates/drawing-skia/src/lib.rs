//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests. Glyphs are drawn by Skia's font machinery from the
//! glyph ids and places the display list gives, unhinted. [`warm_up_frame`] holds every kind of display item, for a
//! host to draw before its first frame.
//!
//! With the feature `vulkan`, [`GraphicsCardRenderer`] draws with Skia's Ganesh engine on Vulkan, through `ash`, onto
//! a swapchain of our own on a window or onto a surface off the screen, on a graphics card or on the software driver
//! with the same code. With the feature `metal`, [`GraphicsCardRenderer`] draws with Ganesh on Metal onto Metal
//! textures, with glyphs by Core Text, and can keep a frame as an image on the graphics card (`KeptImage`) and
//! compose kept images into a texture, for the measuring build's test draws. The crate then links Foundation, which
//! Skia's Metal code calls and skia-bindings names only for macOS. The two features name the same types, and a build
//! turns on one of them.

mod display_list_drawing;
#[cfg(feature = "vulkan")]
mod graphics_card;
mod image;
#[cfg(feature = "metal")]
mod metal;
mod processor;
mod typefaces;
#[cfg(feature = "vulkan")]
mod vulkan;
mod warm_up_frame;

#[cfg(feature = "vulkan")]
pub use graphics_card::{
    Card, CardChoice, GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable,
    NotPresented, PreparationTimes, RendererPreparation, WindowHandles,
};
pub use image::{Image, ImageSize};
#[cfg(feature = "metal")]
pub use metal::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, KeptImage, MetalTexture, NotDrawn,
    PlacedImage, PreparationTimes, RendererPreparation,
};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
pub use warm_up_frame::{WARM_UP_FRAME_SIZE, warm_up_frame};
