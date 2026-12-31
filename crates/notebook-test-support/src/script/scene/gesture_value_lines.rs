use std::time::Duration;

use host_contract::{GestureValues, PointerGestureValues};

use super::SceneLines;
use crate::script::words::Values;

/// One gesture value a scene has the host report in place of its platform's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureValueLine {
    pointer: Pointer,
    value: GestureValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointer {
    Finger,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum GestureValue {
    DragDistance(f32),
    HoldTime(Duration),
    HoldMovement(f32),
    DoubleTapDistance(f32),
}

#[derive(Clone, Copy)]
enum ValueWord {
    DragDistance,
    HoldTime,
    HoldMovement,
    DoubleTapDistance,
}

const POINTERS: &[(&str, Pointer)] = &[("finger", Pointer::Finger), ("mouse", Pointer::Mouse)];

const VALUES: &[(&str, ValueWord)] = &[
    ("drag distance", ValueWord::DragDistance),
    ("hold time", ValueWord::HoldTime),
    ("hold movement", ValueWord::HoldMovement),
    ("double tap distance", ValueWord::DoubleTapDistance),
];

impl GestureValueLine {
    fn read(values: &mut Values<'_>) -> Result<Self, String> {
        let pointer = values.one_of("finger or mouse", POINTERS)?;
        let value = match values.one_of(
            "drag distance, hold time, hold movement or double tap distance",
            VALUES,
        )? {
            ValueWord::DragDistance => GestureValue::DragDistance(distance(values)?),
            ValueWord::HoldTime => {
                let millis = values.number("a whole number of milliseconds")?;
                values.exactly("ms")?;
                GestureValue::HoldTime(Duration::from_millis(millis))
            }
            ValueWord::HoldMovement => GestureValue::HoldMovement(distance(values)?),
            ValueWord::DoubleTapDistance => GestureValue::DoubleTapDistance(distance(values)?),
        };
        Ok(Self { pointer, value })
    }

    /// Puts the line's value in place of the one `host_values` holds.
    pub const fn put_in(self, host_values: &mut GestureValues) {
        let of_pointer: &mut PointerGestureValues = match self.pointer {
            Pointer::Finger => &mut host_values.finger,
            Pointer::Mouse => &mut host_values.mouse,
        };
        match self.value {
            GestureValue::DragDistance(pixels) => of_pointer.drag_distance = Some(pixels),
            GestureValue::HoldTime(time) => of_pointer.hold_time = Some(time),
            GestureValue::HoldMovement(pixels) => of_pointer.hold_movement = Some(pixels),
            GestureValue::DoubleTapDistance(pixels) => {
                of_pointer.double_tap_distance = Some(pixels);
            }
        }
    }

    fn sets_the_same_as(self, other: Self) -> bool {
        self.pointer == other.pointer
            && std::mem::discriminant(&self.value) == std::mem::discriminant(&other.value)
    }
}

fn distance(values: &mut Values<'_>) -> Result<f32, String> {
    let pixels: f32 = values.number("a number of pixels")?;
    if pixels.is_finite() && pixels >= 0.0 {
        Ok(pixels)
    } else {
        Err(format!(
            "a gesture's distance is 0 or more, and {pixels} is not"
        ))
    }
}

impl SceneLines {
    pub(super) fn read_gesture_value(&mut self, values: &mut Values<'_>) -> Result<(), String> {
        let line = GestureValueLine::read(values)?;
        if (self.gesture_values.iter()).any(|earlier| earlier.sets_the_same_as(line)) {
            return Err("the scene names this gesture value already".to_owned());
        }
        self.gesture_values.push(line);
        Ok(())
    }
}
