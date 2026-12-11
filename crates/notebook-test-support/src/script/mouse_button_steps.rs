use crate::script::mouse_phase::MousePhase;
use crate::script::pointer_place::{PointerPlace, PointerStep};
use crate::script::steps::{InputStep, ReadStep, Step};
use crate::script::words::{Values, point};

/// The steps of the mouse's secondary or middle button going down or up alone, as during another button's hold.
pub const MOUSE_BUTTON_STEPS: &[(&str, ReadStep)] = &[
    ("right press at", |values| {
        lone_button_at(MousePhase::SecondaryPress, values)
    }),
    ("right release at", |values| {
        lone_button_at(MousePhase::SecondaryRelease, values)
    }),
    ("middle press at", |values| {
        lone_button_at(MousePhase::MiddlePress, values)
    }),
    ("middle release at", |values| {
        lone_button_at(MousePhase::MiddleRelease, values)
    }),
];

fn lone_button_at(phase: MousePhase, values: &mut Values) -> Result<Step, String> {
    Ok(Step::Input(InputStep::Pointer(
        PointerStep::LoneButton(phase),
        PointerPlace::At(point(values)?),
    )))
}
