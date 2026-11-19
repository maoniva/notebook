//! Lays out a paragraph's text into lines, says where the caret sits, which text offset a point hits, where lines,
//! characters and words begin and end, and
//! fingerprints the fonts and rules a layout depends on.

mod caret;
mod fingerprint;
mod fonts;
mod moving;
mod paragraph;
mod style;

pub use caret::CaretPlace;
pub use fonts::Fonts;
pub use paragraph::{LineLayout, ParagraphLayout, TextLayoutEnvironment};
pub use style::{Paragraph, ParagraphStyle, StyledRange, TextColours, TextStyle};
