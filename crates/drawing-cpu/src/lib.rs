//! Turns a display list into pixels on the processor: a [`drawing::FrameRenderer`] whose target is an [`Image`].

mod image;
mod renderer;

pub use image::{Image, ImageSize};
pub use renderer::Renderer;
