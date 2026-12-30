use std::time::Duration;

use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};

/// A finger going down at `position`, in app area coordinates, and lifting there.
#[must_use]
pub fn finger_tap(position: Point) -> [PointerEvent; 2] {
    [PointerPhase::Down, PointerPhase::Up].map(|phase| PointerEvent {
        pointer: PointerId(1),
        kind: PointerKind::Finger,
        phase,
        position,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
    })
}
