use host_contract::{
    App, HitKind, HostEvent, HostEventKind, HostTime, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::panned_panes::PanesParts;

/// The panes view a finger went down on, while it is down.
pub struct PanesTouched<A> {
    pointer: PointerId,
    parts: PanesParts<A>,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn offer_to_panes(&mut self, event: &HostEvent) -> bool {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return false;
        };
        if pointer.kind != PointerKind::Finger {
            return false;
        }
        if pointer.phase == PointerPhase::Down {
            self.panes_touched =
                self.tree
                    .panned_panes_at(pointer.position)
                    .map(|parts| PanesTouched {
                        pointer: pointer.pointer,
                        parts,
                    });
        }
        let Some(touched) = self
            .panes_touched
            .as_ref()
            .filter(|touched| touched.pointer == pointer.pointer)
        else {
            return false;
        };
        let PanesParts {
            place,
            shares,
            finger,
        } = touched.parts.clone();
        let Some(finger) = finger else {
            return false;
        };
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.panes_touched = None;
        }
        let may_pan = pointer.phase == PointerPhase::Down
            && (finger.may_pan)()
            && self.hit_kind(pointer.position) != HitKind::Toolbar;
        let response = place.take_finger(&shares, pointer, may_pan, event.time);
        if response.pan_started {
            self.cancel_finger_under_panes(pointer, event.time);
            self.requests
                .send((finger.on_pan_started)(*pointer, event.time));
        }
        if let Some(pane) = response.settled {
            self.requests.send((finger.on_settled)(pane));
        }
        if response.taken {
            self.want_frame();
        }
        response.taken
    }

    fn cancel_finger_under_panes(&mut self, pointer: &PointerEvent, time: HostTime) {
        let cancel = PointerEvent {
            phase: PointerPhase::Cancel,
            button: None,
            ..*pointer
        };
        let _ = self.route_pointer(&cancel, time, false);
        self.views_pointer = None;
        let _ = self.tree.offer_to_wrapped(&HostEvent {
            time,
            kind: HostEventKind::Pointer(cancel),
        });
    }
}
