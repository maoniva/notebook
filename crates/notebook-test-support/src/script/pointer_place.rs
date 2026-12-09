use geometry::{Point, Rect, Size};
use notebook_editor::action_named;
use notebook_toolbar::OWN_CONTROL_NAMES;

use crate::script::expectations::DevicePixelRect;
use crate::script::steps::{Expectation, InputStep, ReadStep, Step, point};
use crate::script::words::Values;

/// What a mouse does in a step, at a point of the app area: moves, or presses or releases its primary button, or
/// clicks one of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerStep {
    Move,
    Press,
    Release,
    Click,
    ShiftClick,
    RightClick,
    Leave,
    Cancel,
}

/// Where a pointer step puts the pointer: a point of the app area, or the middle of the control the last frame
/// drew for an action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerPlace {
    At(Point),
    OnControlFor(&'static str),
}

pub const MOUSE_GONE_STEPS: &[(&str, ReadStep)] = &[
    ("pointer leaves at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Leave,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("pointer cancelled at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Cancel,
            PointerPlace::At(point(values)?),
        )))
    }),
];

pub const CONTROL_STEPS: &[(&str, ReadStep)] = &[
    ("press control for", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Press,
            PointerPlace::OnControlFor(control_name(values)?),
        )))
    }),
    ("click control for", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::Click,
            PointerPlace::OnControlFor(control_name(values)?),
        )))
    }),
    ("expect control for", read_expect_control),
    ("expect no control for", |values| {
        Ok(Step::Expect(Expectation::Control(
            control_name(values)?,
            None,
        )))
    }),
    ("expect notebook height", |values| {
        Ok(Step::Expect(Expectation::NotebookHeight(
            values.number("a whole number of pixels")?,
        )))
    }),
];

fn read_expect_control(values: &mut Values) -> Result<Step, String> {
    let mut name = Vec::new();
    while !values.rest_is_empty() && !values.next_is("at") && !values.next_is("ink") {
        name.push(values.word("the name of an action")?.text.as_str());
    }
    let row = named_control(&name.join(" "))?;
    if values.next_is("ink") {
        return read_expect_control_ink(row, values);
    }
    values.exactly("at")?;
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    values.exactly(",")?;
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    Ok(Step::Expect(Expectation::Control(
        row,
        Some(Rect::new(Point::new(x, y), Size::new(width, height))),
    )))
}

fn read_expect_control_ink(row: &'static str, values: &mut Values) -> Result<Step, String> {
    values.exactly("ink")?;
    values.exactly("at")?;
    let x = values.number("an x in device pixels")?;
    let y = values.number("a y in device pixels")?;
    values.exactly(",")?;
    let width = values.number("a width in device pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in device pixels")?;
    values.exactly("device")?;
    values.exactly("pixels")?;
    Ok(Step::Expect(Expectation::ControlInk(
        row,
        DevicePixelRect {
            x,
            y,
            width,
            height,
        },
    )))
}

/// The name of a control: an action's name, or the name of one of the toolbar's own controls.
///
/// # Errors
///
/// Returns an error when the words name neither.
pub fn control_name(values: &mut Values) -> Result<&'static str, String> {
    let name = values
        .rest()
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    named_control(&name)
}

fn named_control(name: &str) -> Result<&'static str, String> {
    action_named(name)
        .map(|row| row.name)
        .or_else(|| OWN_CONTROL_NAMES.iter().copied().find(|own| *own == name))
        .ok_or_else(|| {
            format!("expected the name of an action or of the toolbar's own control, but found \"{name}\"")
        })
}

pub fn action_row(values: &mut Values) -> Result<&'static notebook_editor::ActionRow, String> {
    let name = values
        .rest()
        .iter()
        .map(|word| word.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    action_named(&name)
        .ok_or_else(|| format!("expected the name of an action, but found \"{name}\""))
}
