use geometry::Point;
use notebook_editor::ActionRow;

/// What a mouse's primary button does in a step, at a point of the app area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerStep {
    Move,
    Press,
    Release,
    Click,
    ShiftClick,
}

/// Where a pointer step puts the pointer: a point of the app area, or the middle of the control the last frame
/// drew for an action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerPlace {
    At(Point),
    OnControlFor(&'static ActionRow),
}
