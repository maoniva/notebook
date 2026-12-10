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
            self.let_go_of_release_press_when_its_pointer_lifts(event);
            return EventOutcome::Handled;
        }
        self.let_go_when_the_pressing_pointer_lifts(event);
        if let Some(outcome) = self.outcome_an_overlay_settles(event) {
            self.let_go_of_release_press_when_its_pointer_lifts(event);
            return outcome;
        }
        if self.take_reply_of_a_leaf(event) {
            return EventOutcome::Handled;
        }
        self.send_any_pointer(event);
        self.offer_finger_down_to_panes(event);
        let taken_by_scroller = self.tree.offer_to_scrollers(event);
        let scrolled = taken_by_scroller && is_scroll(event);
        let taken = scrolled || self.route_to_views(event) || taken_by_scroller;
        self.let_go_of_release_press_when_its_pointer_lifts(event);
        self.leave_pressed_finger_to_its_press(event);
        self.follow_pointer_of_views(event, taken);
        if taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn follow_pointer_of_views(&mut self, event: &HostEvent, taken: bool) {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return;
        };
        match pointer.phase {
            PointerPhase::Down if taken => {
                self.views_pointer = Some(pointer.pointer);
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                self.views_pointer = self
                    .views_pointer
                    .filter(|pressed| *pressed != pointer.pointer);
            }
            _ => {}
        }
    }

    pub(super) fn row_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.row_hold.is_some_and(|hold| {
            self.tree
                .list_of_path(hold.list())
                .is_some_and(|list| list.swiping().finger_leans_into_swipe(pointer))
        })
    }
}
