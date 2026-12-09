use host_contract::{
    App, HitKind, HostEvent, HostEventKind, HostTime, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::views_among_wrapped::cancelled;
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
        if !self.panes_hold_a_touch() {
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
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.touched_panes = None;
        }
        self.take_panes_finger(&parts, pointer, false, event.time)
    }

    pub(super) fn offer_finger_down_to_panes(&mut self, event: &HostEvent) {
        let Some(pointer) = finger_going_down(event) else {
            return;
        };
        if self.panes_hold_a_touch() {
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
            && self.hit_kind(pointer.position) != HitKind::Toolbar;
        let _ = self.take_panes_finger(&parts, pointer, may_pan, event.time);
    }

    pub(super) fn leave_pressed_finger_to_its_press(&mut self, event: &HostEvent) {
        let Some(pointer) = finger_going_down(event) else {
            return;
        };
        if self
            .held_press
            .is_some_and(|press| press.pointer == pointer.pointer)
        {
            self.let_panes_go_of_unpanned_touch(pointer.pointer);
        }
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

    fn panes_hold_a_touch(&self) -> bool {
        self.panes_holding_a_touch().is_some()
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
        let response = parts
            .place
            .take_finger(&parts.shares, pointer, may_pan, time);
        if response.pan_started {
            self.cancel_finger_under_panes(pointer, time);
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

    fn cancel_finger_under_panes(&mut self, pointer: &PointerEvent, time: HostTime) {
        let cancel = cancelled(pointer);
        let _ = self.route_pointer(&cancel, time, false);
        self.cancel_leaf_hold(pointer, time);
        self.views_pointer = None;
        let cancel_event = HostEvent {
            time,
            kind: HostEventKind::Pointer(cancel),
        };
        let _ = self.tree.offer_to_scrollers(&cancel_event);
        self.cancel_for_wrapped(pointer, time);
    }
}
