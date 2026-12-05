//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests. Glyphs are drawn by Skia's font machinery from the
//! glyph ids and places the display list gives, unhinted. [`warm_up_frame`] holds every kind of display item, for a
//! host to draw before its first frame. With the feature `metal` it links Foundation, which Skia's Metal code calls
//! and skia-bindings names only for macOS.

mod display_list_drawing;
mod font_variation;
mod image;
#[cfg(feature = "metal")]
mod metal;
mod processor;
mod typefaces;
mod warm_up_frame;

pub use image::{Image, ImageSize};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
pub use warm_up_frame::{WARM_UP_FRAME_SIZE, warm_up_frame};
