//! The display list, as plain data, and the seam every renderer stands behind to draw one, with where a variable
//! font's axes are set by the normalized coordinates a glyph run carries.

mod colour;
mod display_list;
mod font_data;
mod font_variation;
mod frame_renderer;

pub use colour::Colour;
pub use display_list::{
    DisplayItem, DisplayList, Glyph, GlyphRun, Group, Layer, Path, PathStep, RoundedRectShadow,
};
pub use font_data::FontData;
pub use font_variation::VariationAxisValue;
pub use frame_renderer::{FrameRenderer, FrameSize};
