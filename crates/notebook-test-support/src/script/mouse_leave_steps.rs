use crate::script::steps::{InputStep, ReadStep, Step};
use crate::script::words::point;

/// How a script's mouse goes from the window with no button held: it leaves the window, or the platform takes it
/// away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseGone {
    /// The mouse leaves the window.
    Leave,
    /// The platform takes the mouse away.
    Cancel,
}

/// The steps of a mouse leaving the window or cancelled, read beside the others.
pub const MOUSE_LEAVE_AND_CANCEL_STEPS: &[(&str, ReadStep)] = &[
    ("pointer leaves at", |values| {
        Ok(Step::Input(InputStep::MouseGone(
            MouseGone::Leave,
            point(values)?,
        )))
    }),
    ("pointer cancelled at", |values| {
        Ok(Step::Input(InputStep::MouseGone(
            MouseGone::Cancel,
            point(values)?,
        )))
    }),
];
