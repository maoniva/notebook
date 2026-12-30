use crate::describing::{ControlId, DescribedControls};
use crate::keyboard_focus::FocusCause;

/// Where the kit's keyboard focus is, as a leaf that follows the views is told after each event and before each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusSeen {
    /// The control that has the focus: the root's own id while it is on the main control.
    pub focused: ControlId,
    /// Whether the kit draws the ring around it: a key moved or used the focus since the pointer last pressed, and it
    /// is not on the main control.
    pub ring_shows: bool,
}

/// Where a leaf that follows the views asks the kit to move the keyboard's focus, as the app moves it to a field
/// when search opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusRequest {
    /// To `control`, which a view describes or is about to: a control that no view describes yet waits for one that
    /// does, and a control that is disabled leaves the focus where it was.
    MoveTo {
        /// The control the focus moves to.
        control: ControlId,
        /// What moved it, which says whether the ring shows.
        cause: FocusCause,
    },
    /// Back to the control the focus was on at start, as Escape gives it back: the view marked focused at start while
    /// it is described and not disabled, and the main control otherwise.
    BackToStart {
        /// What moved it, which says whether the ring shows.
        cause: FocusCause,
    },
}

/// What the topmost open overlay makes of the host's text input, when it is one leaf, as a dialog is, for a leaf under it
/// that holds its own text input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextInputUnderOverlay {
    /// It leaves the text input as it is, or there is no such overlay.
    LeftAsItIs,
    /// Its field holds the text input, which the kit started for it.
    HeldByItsField,
    /// No text input goes on under it, as under an alert of the platform's.
    Stopped {
        /// The name [`View::overlay`](crate::View::overlay) gave the overlay.
        by: &'static str,
    },
}

/// What a leaf that follows the views is told of the views before each frame and after each event about the host or
/// that something took, or that changed a value or the focus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewsSeen {
    /// The controls the views describe, in tree order.
    pub described: DescribedControls,
    /// Where the kit's keyboard focus is and whether it shows, every time, wherever it moved from.
    pub focus: FocusSeen,
    /// What the topmost open overlay makes of the host's text input.
    pub text_input_under_overlay: TextInputUnderOverlay,
}
