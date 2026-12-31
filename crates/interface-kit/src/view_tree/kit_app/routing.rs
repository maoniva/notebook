use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerPhase,
    RequestId, ServiceResult,
};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::event_kinds::is_scroll;
use crate::view_tree::leaf_context::{KitRequests, LeafContext};

/// The Cancel of `pointer`'s touch, sent to whatever it began.
pub const fn cancelled(pointer: &PointerEvent) -> PointerEvent {
    PointerEvent {
        phase: PointerPhase::Cancel,
        button: None,
        ..*pointer
    }
}

/// Whether `pointer` ends its press: its primary button lifts, or the platform takes it away.
pub fn ends_press(pointer: &PointerEvent) -> bool {
    match pointer.phase {
        PointerPhase::Up => pointer.button == Some(PointerButton::Primary),
        PointerPhase::Cancel => true,
        _ => false,
    }
}

/// The Leave of `pointer`, sent to what it was over.
pub const fn leave_of(pointer: &PointerEvent) -> PointerEvent {
    PointerEvent {
        phase: PointerPhase::Leave,
        button: None,
        ..*pointer
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route(&mut self, event: &HostEvent) -> EventOutcome {
        self.note_touch_that_goes_down(event);
        if self.contest_keeps(event) {
            self.send_any_pointer(event);
            return EventOutcome::Handled;
        }
        let outcome = self.route_the_older_way(event);
        self.end_contests_the_older_routing_won();
        if self.is_in_an_undecided_contest(event) {
            return EventOutcome::Handled;
        }
        outcome
    }

    fn route_the_older_way(&mut self, event: &HostEvent) -> EventOutcome {
        self.leave_finger_to_the_platforms_selection_drag(event);
        let kept_by_leaf = self.leave_finger_to_the_leaf_that_keeps_it(event);
        if self.offer_finger_held_by_panes(event) {
            self.send_any_pointer(event);
            self.let_go_of_presses_the_views_do_not_see_lift(event);
            return EventOutcome::Handled;
        }
        self.let_go_when_the_pressing_pointer_lifts(event);
        if let Some(outcome) = self.outcome_an_overlay_settles(event) {
            self.let_go_of_presses_the_views_do_not_see_lift(event);
            return outcome;
        }
        if self.close_overlay_of_views_pressed_outside(event) {
            self.remember_pointer_with_taken_press(event, true);
            return EventOutcome::Handled;
        }
        if self.take_reply_of_a_leaf(event) || self.take_text_of_an_alert(event) {
            return EventOutcome::Handled;
        }
        if self.goes_down_on_a_page_that_only_scrolls(event) {
            return if self.offer_to_scrollers(event) {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        }
        self.send_any_pointer(event);
        let contested = self.begin_contest(event);
        if contested && self.contest_keeps_from_its_down(event) {
            return EventOutcome::Handled;
        }
        self.offer_finger_down_to_panes(event);
        let undecided = contested || self.is_in_an_undecided_contest(event);
        let taken_by_scroller = !kept_by_leaf && !undecided && self.offer_to_scrollers(event);
        if taken_by_scroller {
            self.follow_pull_of_a_scroller(event);
        }
        if taken_by_scroller && let HostEventKind::Pointer(pointer) = &event.kind {
            self.let_go_of_release_press_held_by(pointer.pointer);
        }
        let scrolled = taken_by_scroller && is_scroll(event);
        let taken = scrolled || self.route_to_views(event) || taken_by_scroller;
        self.let_go_of_release_press_when_its_press_ends(event);
        self.cancel_drag_when_its_press_ends(event);
        self.leave_finger_to_a_press_sent_on_its_down(event);
        self.remember_pointer_with_taken_press(event, taken);
        if taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn goes_down_on_a_page_that_only_scrolls(&self, event: &HostEvent) -> bool {
        matches!(&event.kind, HostEventKind::Pointer(pointer)
            if pointer.phase == PointerPhase::Down
                && self.lies_on_a_page_that_only_scrolls(pointer.position))
    }

    pub(super) fn cancel_what_the_pointer_began(&mut self, pointer: &PointerEvent, time: HostTime) {
        self.cancel_touch_and_no_other(pointer, time);
        self.cancel_leaf_hold(time);
        self.pointer_with_taken_press = None;
    }

    pub(super) fn cancel_touch_and_no_other(&mut self, pointer: &PointerEvent, time: HostTime) {
        let cancel = cancelled(pointer);
        let _ = self.route_pointer(&cancel, time);
        if (self.leaf_hold.as_ref()).is_some_and(|hold| hold.holds(pointer.pointer)) {
            self.cancel_leaf_hold(time);
        }
        self.pointer_with_taken_press = self
            .pointer_with_taken_press
            .filter(|pressed| *pressed != pointer.pointer);
        let cancel_event = HostEvent {
            time,
            kind: HostEventKind::Pointer(cancel),
        };
        let _ = self.offer_to_scrollers(&cancel_event);
    }

    fn let_go_of_presses_the_views_do_not_see_lift(&mut self, event: &HostEvent) {
        self.let_go_when_the_pressing_pointer_lifts(event);
        self.let_go_of_release_press_when_its_press_ends(event);
        self.cancel_drag_when_its_press_ends(event);
        self.cancel_row_hold_whose_pointer_lifts(event);
    }

    fn remember_pointer_with_taken_press(&mut self, event: &HostEvent, taken: bool) {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return;
        };
        match pointer.phase {
            PointerPhase::Down if taken => {
                self.pointer_with_taken_press = Some(pointer.pointer);
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                self.pointer_with_taken_press = self
                    .pointer_with_taken_press
                    .filter(|pressed| *pressed != pointer.pointer);
            }
            _ => {}
        }
    }

    fn take_reply_of_a_leaf(&mut self, event: &HostEvent) -> bool {
        let HostEventKind::ServiceReply { id, result } = &event.kind else {
            return false;
        };
        if !KitRequests::<A>::is_kit_request(*id) {
            return self.take_drained_reply(*id, result);
        }
        if let Some((leaf, place)) = self.requests.take_asker(*id) {
            leaf.reply(
                *id,
                result,
                &mut LeafContext::new(&mut self.requests, &leaf, place),
            );
        }
        true
    }

    fn take_text_of_an_alert(&mut self, event: &HostEvent) -> bool {
        let HostEventKind::AlertTextChanged { alert, .. } = &event.kind else {
            return false;
        };
        if let Some((leaf, place)) = self.requests.asker_still_waiting(*alert) {
            let mut context = LeafContext::new(&mut self.requests, &leaf, place);
            leaf.platform_event(event, &mut context);
        }
        true
    }

    fn take_drained_reply(&mut self, id: RequestId, result: &ServiceResult) -> bool {
        let Some((leaf, place)) = self.requests.take_drainer(id) else {
            return false;
        };
        leaf.reply_to_drained(
            id,
            result,
            &mut LeafContext::new(&mut self.requests, &leaf, place),
        ) == EventOutcome::Handled
    }
}
