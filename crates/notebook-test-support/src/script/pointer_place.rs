use geometry::Point;
use notebook_editor::{ActionRow, action_named};

use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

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

pub const CONTROL_STEPS: &[(&str, ReadStep)] = &[
    ("press control for", |values| {
        Ok(Step::Pointer(
            PointerStep::Press,
            PointerPlace::OnControlFor(action_row(values)?),
        ))
    }),
    ("click control for", |values| {
        Ok(Step::Pointer(
            PointerStep::Click,
            PointerPlace::OnControlFor(action_row(values)?),
        ))
    }),
];

pub fn action_row(values: &mut Values) -> Result<&'static ActionRow, String> {
    let name = values
        .rest()
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    action_named(&name)
        .ok_or_else(|| format!("expected the name of an action, but found \"{name}\""))
}
