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

#[cfg(feature = "measuring")]
pub use graphics_card::measuring;
#[cfg(feature = "graphics-card")]
pub use graphics_card::{
    Adapter, GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, KeptPipelines,
    NotPresented, PreparationSettings, PreparationTimes, RendererPreparation,
};
pub use image::{Image, ImageSize};

/// How far a frame the graphics card target draws may differ from the same frame drawn by the processor target, in
/// any channel of any pixel.
///
/// It holds on the graphics card and on the software driver: the check `graphics-card-pixels` finds at most 1 on its
/// page, the real program's frames under `livetree task end-to-end` reach 2 at a few pixels on glyph edges, and a
/// colour emoji's picture, sampled from a texture on the graphics card and from memory on the processor, reaches 3 at
/// two pixels of its edge in the script `emoji-are-whole-characters` and 4 at two pixels of a picture drawn smaller
/// than its size in the check's page, both on the software driver. A comparison of a frame the apps drew with an
/// image the processor target drew allows this much.
pub const GRAPHICS_CARD_CHANNEL_DIFFERENCE: u8 = 4;
pub use processor::ProcessorRenderer;
