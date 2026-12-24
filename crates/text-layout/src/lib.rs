//! Lays out a paragraph's text into lines, says where the caret sits, which text offset a point hits, which word
//! lies under it and where lines, characters and words begin and end, and fingerprints the fonts and rules a layout
//! depends on.

mod caret;
mod emoji_sizing;
mod fingerprint;
mod fonts;
mod moving;
mod paragraph;
mod selection;
mod style;
mod words;

pub use caret::{CaretOffset, CaretPlace, LineAffinity};
pub use emoji_sizing::EmojiSizing;
pub use fingerprint::fingerprint_with;
pub use fonts::Fonts;
pub use paragraph::{LineLayout, ParagraphLayout};
pub use style::{Paragraph, ParagraphStyle, StyledRange, TextColours, TextStyle};
