use geometry::{Point, Rect, Size};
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
    ("expect control for", read_expect_control),
    ("expect no control for", |values| {
        Ok(Step::ExpectControl(action_row(values)?, None))
    }),
    ("expect notebook height", |values| {
        Ok(Step::ExpectNotebookHeight(
            values.number("a whole number of pixels")?,
        ))
    }),
];

fn read_expect_control(values: &mut Values) -> Result<Step, String> {
    let mut name = Vec::new();
    while !values.rest_is_empty() && !values.next_is("at") {
        name.push(values.word("the name of an action")?.text.as_str());
    }
    let name = name.join(" ");
    let row = action_named(&name)
        .ok_or_else(|| format!("expected the name of an action, but found \"{name}\""))?;
    values.exactly("at")?;
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    values.exactly(",")?;
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    Ok(Step::ExpectControl(
        row,
        Some(Rect::new(Point::new(x, y), Size::new(width, height))),
    ))
}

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
