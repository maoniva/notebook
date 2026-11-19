//! What input means: the table of actions, typing, selection gestures and caret movement.
//!
//! So far it gives scrolling its meaning: [`ViewportScrolling`] turns scrolling input into movement of a notebook
//! view's viewport, with momentum after a trackpad gesture when the host leaves the momentum to the app. And
//! [`CaretBlink`] says when the caret is shown as it blinks.

mod actions;
mod caret_blink;
mod viewport_scrolling;

pub use actions::{
    ACTIONS, Action, ActionRow, CaretMovement, KeyChord, action_for_key, action_for_text_command,
    action_named,
};
pub use caret_blink::CaretBlink;

pub use viewport_scrolling::{
    FINGERS_STILL_BEFORE_LIFT, MOMENTUM_KEPT_PER_MILLISECOND, MOMENTUM_REFRESH_INTERVAL,
    MOMENTUM_STOP_SPEED, SCROLL_LINE_IN_TEXT_LINES, ViewportScrolling,
};
