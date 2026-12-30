//! Tests of `drawing-skia` through its public interface.

mod display_lists;
mod drawn;
mod emoji;
mod every_kind_of_item;
mod faded_items;
mod fading_rect;
mod filled_rects;
#[cfg(feature = "vulkan")]
mod frames_not_presented;
mod glyphs;
#[cfg(any(feature = "metal", feature = "vulkan"))]
mod graphics_card_engine;
#[cfg(feature = "vulkan")]
mod graphics_card_pixels;
mod groups;
mod image_pixels;
mod ink;
#[cfg(feature = "vulkan")]
mod kept_pipelines;
#[cfg(any(
    feature = "vulkan",
    feature = "metal",
    feature = "graphite-vulkan",
    feature = "graphite-metal"
))]
mod off_screen_drawing;
mod rounded_rect_shadow;
mod shapes;
mod stored_image;
mod surfaces;
mod surfaces_laid_over_one_another;
#[cfg(feature = "vulkan")]
mod unfinished_preparation;
mod variable_font;
