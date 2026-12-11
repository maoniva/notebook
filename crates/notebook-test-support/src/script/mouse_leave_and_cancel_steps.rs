use crate::script::steps::{InputStep, ReadStep, Step};
use crate::script::words::point;

/// What a script's mouse does with no button held: it leaves the window, or the platform takes it away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseLeaveOrCancel {
    /// The mouse leaves the window.
    Leave,
    /// The platform takes the mouse away.
    Cancel,
}

/// The steps of a mouse leaving the window or cancelled, read beside the others.
pub const MOUSE_LEAVE_AND_CANCEL_STEPS: &[(&str, ReadStep)] = &[
    ("pointer leaves at", |values| {
        Ok(Step::Input(InputStep::MouseLeaveOrCancel(
            MouseLeaveOrCancel::Leave,
            point(values)?,
        )))
    }),
    ("pointer cancelled at", |values| {
        Ok(Step::Input(InputStep::MouseLeaveOrCancel(
            MouseLeaveOrCancel::Cancel,
            point(values)?,
        )))
    }),
];
