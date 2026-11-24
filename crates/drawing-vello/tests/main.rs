//! Tests of `drawing-vello` through its public interface.

mod emoji;
mod fading_rect;
mod frame_renderer;
#[cfg(feature = "graphics-card")]
mod graphics_card_pixels;
mod image_from_pixels;
#[cfg(feature = "measuring")]
mod kept_textures;
mod paragraph;
mod rounded_rect;
mod rounded_rect_shadow;
mod scaled;
#[cfg(feature = "measuring-skia")]
mod skia_display_list;
mod stored_image;
mod stroke_and_clip;
