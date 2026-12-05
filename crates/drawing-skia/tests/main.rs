//! Tests of `drawing-skia` through its public interface.

mod filled_rects;
#[cfg(any(feature = "metal", feature = "vulkan"))]
mod graphics_card_engine;
