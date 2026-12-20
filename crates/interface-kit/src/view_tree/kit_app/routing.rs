use host_contract::{EventOutcome, HostEvent, HostEventKind, PointerEvent, PointerPhase};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::event_kinds::is_scroll;

/// The Cancel of `pointer`'s touch, sent to whatever it began.
pub const fn cancelled(pointer: &PointerEvent) -> PointerEvent {
    PointerEvent {
        phase: PointerPhase::Cancel,
        button: None,
        ..*pointer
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
        if self.take_reply_of_a_leaf(event) {
            return EventOutcome::Handled;
        }
        self.send_any_pointer(event);
        self.offer_finger_down_to_panes(event);
        let taken_by_scroller = self.tree.offer_to_scrollers(event);
        if taken_by_scroller && let HostEventKind::Pointer(pointer) = &event.kind {
            self.let_go_of_release_press_held_by(pointer.pointer);
        }
        let scrolled = taken_by_scroller && is_scroll(event);
        let taken = scrolled || self.route_to_views(event) || taken_by_scroller;
        self.let_go_of_release_press_when_its_pointer_lifts(event);
        self.leave_finger_to_a_press_sent_on_its_down(event);
        self.remember_pointer_with_taken_press(event, taken);
        if taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn let_go_of_presses_the_views_do_not_see_lift(&mut self, event: &HostEvent) {
        self.let_go_when_the_pressing_pointer_lifts(event);
        self.let_go_of_release_press_when_its_pointer_lifts(event);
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
}
