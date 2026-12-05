//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests.

mod image;
mod processor;

pub use image::{Image, ImageSize};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
