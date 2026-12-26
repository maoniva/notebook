//! The display list, as plain data, with the platform view slots a host lays its own views at, and the seam every
//! renderer stands behind to draw one, with where a variable font's axes are set by the normalized coordinates a
//! glyph run carries.

mod colour;
mod display_list;
mod fingerprint;
mod font_data;
mod font_variation;
mod frame_renderer;
mod platform_view_slot;
mod step_hash;

pub use colour::Colour;
pub use display_list::{
    DisplayItem, DisplayList, Glyph, GlyphRun, Group, Layer, Path, PathStep, RoundedRectShadow,
};
pub use font_data::FontData;
pub use font_variation::VariationAxisValue;
pub use frame_renderer::{FrameRenderer, FrameSize, KeptImageCounts, KeptImagesToLetGo};
pub use platform_view_slot::{ClippedPlace, PlatformPasteControl, PlatformViewSlot, SplitAtSlots};
pub use step_hash::{HASH_OF_NO_STEPS, hash_after_index, hash_after_row};
