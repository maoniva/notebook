//! What input means: the table of actions, typing, selection gestures and caret movement.
//!
//! So far it gives scrolling its meaning: [`ViewportScrolling`] turns scrolling input into movement of a notebook
//! view's viewport.

mod viewport_scrolling;

pub use viewport_scrolling::{SCROLL_LINE_IN_TEXT_LINES, ViewportScrolling};
