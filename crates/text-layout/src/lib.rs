//! Lays out a paragraph's text into lines, says where the caret sits, which text offset a point hits and which
//! word lies under it, and fingerprints the fonts and rules a layout depends on.

mod caret;
mod fingerprint;
mod fonts;
mod paragraph;
mod selection;
mod style;
mod words;

pub use caret::CaretPlace;
pub use fonts::Fonts;
pub use paragraph::{LineLayout, ParagraphLayout, TextLayoutEnvironment};
pub use selection::SelectedText;
pub use style::{Paragraph, ParagraphStyle, StyledRange, TextColours, TextStyle};
