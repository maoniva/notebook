//! The controls: layout, hit testing, focus, animation, and the display lists that draw them.
//!
//! A [`Button`] is a control, square with letters or a [`Picture`], wide with a word, or one segment of a segmented
//! control, which can be shown on and can be disabled. A [`Row`] lays controls and dividers out side by side on a
//! rounded bar of glass, says which control a point hits, follows the pointer to hover, hold and activate them,
//! scrolls sideways inside the bar when it is narrower than its controls, and draws them into a display list, faded
//! part way when a [`Fade`] says so. Every size, colour and timing comes from its [`Theme`], whose
//! [`ControlSizes`] depend on the pointer.

mod button;
mod fade;
mod picture;
mod row;
mod theme;

pub use button::{Button, ButtonShape};
pub use fade::Fade;
pub use picture::{PICTURE_GRID, Picture, PictureStep};
pub use row::{ControlLook, PointerLook, Row, RowItem, RowResponse};
pub use theme::{ControlSizes, Theme};
