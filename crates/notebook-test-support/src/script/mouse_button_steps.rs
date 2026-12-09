use crate::script::pointer_place::{PointerPlace, PointerStep};
use crate::script::steps::{InputStep, ReadStep, Step};
use crate::script::words::point;

/// The steps of the mouse's secondary or middle button going down or up alone, read beside the others.
pub const MOUSE_BUTTON_STEPS: &[(&str, ReadStep)] = &[
    ("right press at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::RightPress,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("right release at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::RightRelease,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("middle press at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::MiddlePress,
            PointerPlace::At(point(values)?),
        )))
    }),
    ("middle release at", |values| {
        Ok(Step::Input(InputStep::Pointer(
            PointerStep::MiddleRelease,
            PointerPlace::At(point(values)?),
        )))
    }),
];
