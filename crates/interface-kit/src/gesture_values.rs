use std::time::Duration;

use host_contract::{GestureValues, PointerKind};

use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::second_press::CLICK_DISTANCE;

const HOLD_TIME: Duration = Duration::from_millis(500);
const FINGER_HOLD_MOVEMENT: f32 = 10.0;
const DOUBLE_TAP_DISTANCE: f32 = 45.0;
const MOUSE_DRAG_DISTANCE: f32 = 4.0;
const MOUSE_HOLD_MOVEMENT: f32 = 4.0;

/// The distances, in pixels, and times by which the gestures of one kind of pointer are told apart: the host's, and the
/// kit's own for each the host has none of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureValuesInEffect {
    /// How far the pointer goes from where it went down before it drags.
    pub drag_distance: f32,
    /// How long the pointer rests before it holds.
    pub hold_time: Duration,
    /// How far the pointer may move from where it went down and still hold.
    pub hold_movement: f32,
    /// How far apart two taps may be and still be a double tap.
    pub double_tap_distance: f32,
}

impl GestureValuesInEffect {
    /// Those for a pointer of `kind` on a host that reports `host`.
    #[must_use]
    pub fn of(host: GestureValues, kind: PointerKind) -> Self {
        let own = Self::of_the_kit(kind);
        let host = host.of(kind);
        Self {
            drag_distance: host.drag_distance.unwrap_or(own.drag_distance),
            hold_time: host.hold_time.unwrap_or(own.hold_time),
            hold_movement: host.hold_movement.unwrap_or(own.hold_movement),
            double_tap_distance: host.double_tap_distance.unwrap_or(own.double_tap_distance),
        }
    }

    const fn of_the_kit(kind: PointerKind) -> Self {
        match kind {
            PointerKind::Finger => Self {
                drag_distance: FINGER_DRAG_DISTANCE,
                hold_time: HOLD_TIME,
                hold_movement: FINGER_HOLD_MOVEMENT,
                double_tap_distance: DOUBLE_TAP_DISTANCE,
            },
            PointerKind::Mouse | PointerKind::Pen => Self {
                drag_distance: MOUSE_DRAG_DISTANCE,
                hold_time: HOLD_TIME,
                hold_movement: MOUSE_HOLD_MOVEMENT,
                double_tap_distance: CLICK_DISTANCE,
            },
        }
    }
}
