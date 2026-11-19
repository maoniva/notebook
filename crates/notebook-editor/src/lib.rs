//! What input means: the table of actions, typing, selection gestures and caret movement.
//!
//! So far it gives scrolling its meaning: [`ViewportScrolling`] turns scrolling input into movement of a notebook
//! view's viewport, with momentum after a trackpad gesture when the host leaves the momentum to the app. And
//! [`CaretBlink`] says when the caret is shown as it blinks, and [`ClickCounting`] counts presses into the double and
//! triple clicks that select by word and by block. [`DragScrolling`] scrolls while a selection is dragged past the
//! viewport.

mod caret_blink;
mod click_counting;
mod drag_scrolling;
mod viewport_scrolling;

pub use caret_blink::CaretBlink;
pub use click_counting::{CLICK_DISTANCE, ClickCounting, SelectingBy};
pub use drag_scrolling::{DRAG_SCROLL_SPEED_PER_PIXEL, DRAG_SCROLL_TOP_SPEED, DragScrolling};

pub use viewport_scrolling::{
    FINGERS_STILL_BEFORE_LIFT, MOMENTUM_KEPT_PER_MILLISECOND, MOMENTUM_REFRESH_INTERVAL,
    MOMENTUM_STOP_SPEED, SCROLL_LINE_IN_TEXT_LINES, ViewportScrolling,
};
