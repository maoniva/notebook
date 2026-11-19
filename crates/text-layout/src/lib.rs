//! Lays out a paragraph's text into lines, and fingerprints the fonts and rules a layout depends on.

mod fingerprint;
mod fonts;
mod paragraph;

pub use fonts::Fonts;
pub use paragraph::{LineLayout, ParagraphLayout, TextLayoutEnvironment};
