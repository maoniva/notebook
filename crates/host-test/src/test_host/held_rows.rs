use std::time::Duration;

use geometry::Point;
use host_contract::{
    App, HeldRows, HostEventKind, HostTime, PointerEvent, PointerId, PointerKind, PointerPhase,
};

use super::TestHost;

const HELD_LONG_ENOUGH: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug)]
struct FingerDown {
    pointer: PointerId,
    at: Point,
    lifts_a_row_at: HostTime,
}

#[derive(Debug, Default)]
pub(super) struct HeldRowGesture {
    first_finger_down: Option<FingerDown>,
    row_is_lifted: bool,
}

impl<A: App> TestHost<A> {
    pub(super) fn follow_finger_on_a_row(&mut self, pointer: &PointerEvent) {
        if pointer.kind != PointerKind::Finger
            || self.state.abilities.held_rows != HeldRows::LiftedByPlatform
        {
            return;
        }
        let gesture = &mut self.held_row_gesture;
        match pointer.phase {
            PointerPhase::Down => {
                gesture.first_finger_down.get_or_insert(FingerDown {
                    pointer: pointer.pointer,
                    at: pointer.position,
                    lifts_a_row_at: HostTime(self.time.0 + HELD_LONG_ENOUGH),
                });
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                gesture
                    .first_finger_down
                    .take_if(|finger| finger.pointer == pointer.pointer);
            }
            _ => {}
        }
    }

    pub(super) const fn forget_finger_on_a_row(&mut self) {
        self.held_row_gesture.first_finger_down = None;
    }

    pub(super) fn held_row_lifts_at(&self) -> Option<HostTime> {
        self.held_row_gesture
            .first_finger_down
            .map(|finger| finger.lifts_a_row_at)
    }

    pub(super) fn lift_held_row(&mut self) {
        let Some(finger) = self.held_row_gesture.first_finger_down.take() else {
            return;
        };
        let Some(row) = self.app.held_row() else {
            return;
        };
        self.held_row_gesture.row_is_lifted = true;
        self.deliver(HostEventKind::HeldRowLifted {
            id: row.id,
            at: finger.at,
        });
        self.refresh();
        self.put_back_row_of_closed_menu();
    }

    pub(super) fn put_back_row_of_closed_menu(&mut self) {
        if self.platform_menu().is_none()
            && std::mem::take(&mut self.held_row_gesture.row_is_lifted)
        {
            self.deliver(HostEventKind::LiftedRowBack);
        }
    }
}
