use host_contract::{
    App, HitKind, HostEvent, HostEventKind, HostTime, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};

use crate::describing::moved_from_place;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::cancelled;
use crate::view_tree::panned_panes::PanesParts;

const fn finger_of(event: &HostEvent) -> Option<&PointerEvent> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if matches!(pointer.kind, PointerKind::Finger) => {
            Some(pointer)
        }
        _ => None,
    }
}

fn finger_going_down(event: &HostEvent) -> Option<&PointerEvent> {
    finger_of(event).filter(|pointer| pointer.phase == PointerPhase::Down)
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn offer_finger_held_by_panes(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = finger_of(event).filter(|pointer| pointer.phase != PointerPhase::Down)
        else {
            return false;
        };
        let Some(parts) = self.touched_panes.clone() else {
            return false;
        };
        if self.panes_holding_a_touch().is_none() {
            self.touched_panes = None;
            return false;
        }
        if !parts.place.holds(pointer.pointer) {
            return false;
        }
        if !parts.place.pans_with(pointer.pointer) && self.row_leans_into_swipe(pointer) {
            self.let_panes_go_of_unpanned_touch(pointer.pointer);
            return false;
        }
        if pointer.phase == PointerPhase::Move && self.is_in_an_undecided_contest(event) {
            return false;
        }
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.touched_panes = None;
        }
        self.take_panes_finger(&parts, pointer, false, event.time)
    }

    pub(super) fn offer_finger_down_to_panes(&mut self, event: &HostEvent) {
        let Some(pointer) = finger_going_down(event) else {
            return;
        };
        if self.panes_holding_a_touch().is_some()
            || self.a_finger_swipes_a_row()
            || self.overlay_of_views_holds(pointer.position)
        {
            return;
        }
        self.touched_panes = self.tree.panned_panes_at(pointer.position);
        let Some(parts) = self.touched_panes.clone() else {
            return;
        };
        let may_pan = parts
            .finger_pan
            .as_ref()
            .is_some_and(|finger_pan| (finger_pan.may_pan)())
            && !matches!(
                self.hit_kind(pointer.position),
                HitKind::Toolbar | HitKind::SelectionHandle
            );
        let _ = self.take_panes_finger(&parts, pointer, may_pan, event.time);
    }

    pub(super) fn leave_finger_to_a_press_sent_on_its_down(&mut self, event: &HostEvent) {
        let Some(pointer) = finger_going_down(event) else {
            return;
        };
        if self
            .held_press
            .is_some_and(|press| press.holds(pointer.pointer))
        {
            self.let_panes_go_of_unpanned_touch(pointer.pointer);
        }
    }

    fn leaf_keeps_finger(&self, event: &HostEvent) -> bool {
        let Some(finger) = finger_of(event).filter(|finger| finger.phase != PointerPhase::Down)
        else {
            return false;
        };
        (self.leaf_hold.as_ref())
            .filter(|hold| hold.holds(finger.pointer))
            .is_some_and(|hold| {
                hold.leaf.keeps_finger_from_scrolling(&PointerEvent {
                    position: moved_from_place(finger.position, hold.leaf_place),
                    ..*finger
                })
            })
    }

    pub(super) fn leave_finger_to_the_leaf_that_keeps_it(&mut self, event: &HostEvent) -> bool {
        if !self.leaf_keeps_finger(event) {
            return false;
        }
        let Some(finger) = finger_of(event) else {
            return false;
        };
        self.let_panes_go_of_unpanned_touch(finger.pointer);
        let _ = self.offer_to_scrollers(&HostEvent {
            time: event.time,
            kind: HostEventKind::Pointer(cancelled(finger)),
        });
        true
    }

    pub(super) fn let_panes_go_of_unpanned_touch(&mut self, pointer: PointerId) {
        let Some(parts) = self.panes_holding_a_touch() else {
            return;
        };
        let let_go = parts.place.let_go_of_unpanned_touch(pointer);
        if let_go {
            self.touched_panes = None;
        }
    }

    pub(super) fn leave_finger_to_the_platforms_selection_drag(&mut self, event: &HostEvent) {
        if event.kind != HostEventKind::PlatformSelectionDragStarted {
            return;
        }
        let Some(parts) = self.panes_holding_a_touch().cloned() else {
            return;
        };
        self.touched_panes = None;
        if let Some(pane) = parts.place.let_go_of_finger()
            && let Some(finger_pan) = &parts.finger_pan
        {
            self.requests
                .send((finger_pan.on_settled)(pane, event.time));
        }
        self.want_frame();
    }

    fn panes_holding_a_touch(&self) -> Option<&PanesParts<A>> {
        self.touched_panes
            .as_ref()
            .filter(|parts| parts.place.holds_a_touch())
    }

    fn take_panes_finger(
        &mut self,
        parts: &PanesParts<A>,
        pointer: &PointerEvent,
        may_pan: bool,
        time: HostTime,
    ) -> bool {
        let Some(finger_pan) = &parts.finger_pan else {
            return false;
        };
        let response = parts.place.take_finger(pointer, may_pan, time);
        if response.pan_started {
            self.cancel_what_the_pointer_began(pointer, time);
            self.requests
                .send((finger_pan.on_pan_started)(*pointer, time));
        }
        if let Some(pane) = response.settled {
            self.requests.send((finger_pan.on_settled)(pane, time));
        }
        if response.taken {
            self.want_frame();
        }
        response.taken
    }
}
