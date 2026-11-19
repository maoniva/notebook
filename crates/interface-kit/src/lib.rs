//! The controls: layout, hit testing, focus, animation, and the display lists that draw them.
//!
//! A [`Button`] is a control with a label, which can be shown on and can be disabled. A [`Row`] lays buttons out
//! side by side on a rounded backing, says which control a point hits, follows the pointer to hover, hold and
//! activate them, and draws them into a display list, faded part way when a [`Fade`] says so. Every size, colour and
//! timing comes from its [`Theme`].

mod button;
mod fade;
mod row;
mod theme;

pub use button::Button;
pub use fade::Fade;
pub use row::{ControlLook, PointerLook, Row, RowResponse};
pub use theme::Theme;
