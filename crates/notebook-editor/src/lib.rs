//! What input means: the table of actions, typing, selection gestures and caret movement.
//!
//! [`ACTIONS`] is the table of actions: every action's name and the keys that name it under each key convention,
//! which [`action_for_key`] looks up, and which the platform's text commands name through
//! [`action_for_text_command`]. [`move_selection`] moves the caret or the selection head over the loaded blocks.
//!
//! It gives scrolling its meaning: [`ViewportScrolling`] turns scrolling input into movement of a notebook
//! view's viewport, with momentum after a trackpad gesture when the host leaves the momentum to the app. And
//! [`CaretBlink`] says when the caret is shown as it blinks, and [`ClickCounting`] counts presses into the double and
//! triple clicks that select by word and by block. [`DragScrolling`] scrolls while a selection is dragged past the
//! viewport.

mod actions;
mod caret_blink;
mod caret_movement;
mod click_counting;
mod drag_scrolling;
mod viewport_scrolling;

pub use actions::{
    ACTIONS, Action, ActionRow, CaretMovement, ChordKey, KeyChord, NotebookEnd, action_for_key,
    action_for_text_command, action_named,
};
pub use caret_blink::CaretBlink;
pub use caret_movement::{CaretBlock, SelectionMove, move_selection};
pub use click_counting::{CLICK_DISTANCE, ClickCounting, SelectingBy};
pub use drag_scrolling::{DRAG_SCROLL_SPEED_PER_PIXEL, DRAG_SCROLL_TOP_SPEED, DragScrolling};

pub use viewport_scrolling::{
    FINGERS_STILL_BEFORE_LIFT, MOMENTUM_KEPT_PER_MILLISECOND, MOMENTUM_REFRESH_INTERVAL,
    MOMENTUM_STOP_SPEED, SCROLL_LINE_IN_TEXT_LINES, ViewportScrolling,
};
