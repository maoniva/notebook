//! Lays out a styled paragraph into lines, and answers where the caret sits and which text offset a point hits.

mod fingerprint;
mod fonts;
mod paragraph;

pub use fonts::Fonts;
pub use paragraph::{LineLayout, ParagraphLayout, TextLayoutEnvironment};
