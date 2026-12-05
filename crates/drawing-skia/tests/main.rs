//! Tests of `drawing-skia` through its public interface.

mod drawn;
mod emoji;
mod fading_rect;
mod filled_rects;
mod glyphs;
#[cfg(any(feature = "metal", feature = "vulkan"))]
mod graphics_card_engine;
mod groups;
mod image_pixels;
mod ink;
#[cfg(feature = "metal")]
mod metal_drawing;
mod rounded_rect_shadow;
mod shapes;
mod stored_image;
mod variable_font;
mod warm_up_frame;
