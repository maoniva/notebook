//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests. Glyphs are drawn by Skia's font machinery from the
//! glyph ids and places the display list gives, unhinted. [`warm_up_frame`] holds every kind of display item, for a
//! host to draw before its first frame.
//!
//! With the feature `metal` it draws onto Metal textures too, with Skia's Ganesh engine, through
//! [`GraphicsCardRenderer`], with glyphs by Core Text; it links Foundation, which Skia's Metal code calls and
//! skia-bindings names only for macOS.

mod display_list_drawing;
mod image;
#[cfg(feature = "metal")]
mod metal;
mod processor;
mod typefaces;
mod warm_up_frame;

pub use image::{Image, ImageSize};
#[cfg(feature = "metal")]
pub use metal::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, MetalTexture, NotDrawn,
    PreparationTimes, RendererPreparation,
};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
pub use warm_up_frame::{WARM_UP_FRAME_SIZE, warm_up_frame};
