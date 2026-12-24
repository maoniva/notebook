use host_contract::{HostEvent, HostEventKind, HostTime, PointerEvent, PointerPhase};

use crate::kit_scroller::PressedMove;
use crate::view_tree::dragging::BegunDrag;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::lifts;
use crate::view_tree::view::DragStart;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn begin_drag(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<DragStart> {
        if self.dragging.is_some() {
            return None;
        }
        let drag = self.drag_at(pointer.position)?;
        let start = drag.start;
        self.dragging = Some(BegunDrag::start(
            drag,
            pointer.pointer,
            pointer.position,
            time,
        ));
        Some(start)
    }

    pub(super) fn route_drag(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        self.let_go_of_drag_whose_handle_is_gone();
        self.follow_waiting_drag(pointer, time);
        let Some(BegunDrag::Holding(mut drag)) = self.dragging.take_if(|dragging| {
            matches!(dragging, BegunDrag::Holding(_)) && dragging.is_followed(pointer.pointer)
        }) else {
            return false;
        };
        if pointer.phase == PointerPhase::Cancel {
            BegunDrag::Holding(drag).cancel();
            self.tree.show_views_of_hovered_row(None);
            return true;
        }
        if lifts(pointer) {
            if let Some(action) = drag.release(pointer.position, time) {
                self.requests.send(action);
            }
            self.show_views_of_hovered_row(Some(pointer.position));
            return true;
        }
        match pointer.phase {
            PointerPhase::Move | PointerPhase::Enter => {
                drag.move_to(pointer.position, time);
            }
            PointerPhase::Leave => self.tree.show_views_of_hovered_row(None),
            PointerPhase::Up | PointerPhase::Down | PointerPhase::Cancel => {}
        }
        self.dragging = Some(BegunDrag::Holding(drag));
        true
    }

    fn follow_waiting_drag(&mut self, pointer: &PointerEvent, time: HostTime) {
        let Some(BegunDrag::Waiting(mut drag)) = self.dragging.take_if(|dragging| {
            matches!(dragging, BegunDrag::Waiting(_)) && dragging.is_followed(pointer.pointer)
        }) else {
            return;
        };
        let is_moved_or_let_go =
            matches!(pointer.phase, PointerPhase::Move | PointerPhase::Enter) || lifts(pointer);
        let pressed_move = match pointer.phase {
            PointerPhase::Cancel => return,
            _ if is_moved_or_let_go => drag.follow(pointer.position, time),
            _ => PressedMove::TooShort,
        };
        match pressed_move {
            PressedMove::TooShort => self.dragging = Some(BegunDrag::Waiting(drag)),
            PressedMove::Along => {
                self.cancel_what_the_pointer_began(pointer, time);
                self.dragging = Some(BegunDrag::Holding(drag.hold()));
            }
            PressedMove::Across => {}
        }
    }

    pub(super) fn cancel_drag_when_its_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && lifts(pointer)
            && let Some(dragging) =
                (self.dragging).take_if(|dragging| dragging.is_followed(pointer.pointer))
        {
            dragging.cancel();
        }
    }

    pub(super) fn let_go_of_drag_whose_handle_is_gone(&mut self) {
        let handle_is_gone = (self.dragging.as_ref())
            .is_some_and(|dragging| !self.views_hold_drag_of(dragging.value()));
        if handle_is_gone && let Some(dragging) = self.dragging.take() {
            dragging.cancel();
        }
    }
}
