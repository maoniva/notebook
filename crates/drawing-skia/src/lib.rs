//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests. With the feature `metal` it links Foundation,
//! which Skia's Metal code calls and skia-bindings names only for macOS.

mod image;
#[cfg(feature = "metal")]
mod metal;
mod processor;

pub use image::{Image, ImageSize};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
