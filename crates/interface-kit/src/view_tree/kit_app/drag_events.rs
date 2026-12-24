use host_contract::{
    HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerPhase,
};

use crate::view_tree::dragging::{Dragging, WaitingDragMove};
use crate::view_tree::kit_app::KitApp;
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
        self.dragging = Some(Dragging::start(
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
        let Some(dragging) = self
            .dragging
            .as_mut()
            .filter(|dragging| !dragging.is_waiting() && dragging.is_followed(pointer.pointer))
        else {
            return false;
        };
        match pointer.phase {
            PointerPhase::Move | PointerPhase::Enter => dragging.move_to(pointer.position, time),
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                if let Some(dragging) = self.dragging.take()
                    && let Some(action) = dragging.release(pointer.position, time)
                {
                    self.requests.send(action);
                }
                self.show_views_of_hovered_row(Some(pointer.position));
            }
            PointerPhase::Cancel => {
                if let Some(dragging) = self.dragging.take() {
                    dragging.cancel();
                }
                self.tree.show_views_of_hovered_row(None);
            }
            PointerPhase::Leave => self.tree.show_views_of_hovered_row(None),
            PointerPhase::Up | PointerPhase::Down => {}
        }
        true
    }

    fn follow_waiting_drag(&mut self, pointer: &PointerEvent, time: HostTime) {
        let moves = match pointer.phase {
            PointerPhase::Move | PointerPhase::Enter => true,
            PointerPhase::Up => pointer.button == Some(PointerButton::Primary),
            PointerPhase::Down | PointerPhase::Leave | PointerPhase::Cancel => false,
        };
        let Some(mut dragging) = self.dragging.take_if(|dragging| {
            moves && dragging.is_waiting() && dragging.is_followed(pointer.pointer)
        }) else {
            return;
        };
        match dragging.follow_while_waiting(pointer.position, time) {
            WaitingDragMove::TooShort => self.dragging = Some(dragging),
            WaitingDragMove::Along => {
                self.cancel_what_the_pointer_began(pointer, time);
                dragging.hold();
                self.dragging = Some(dragging);
            }
            WaitingDragMove::Across => {}
        }
    }

    pub(super) fn drop_waiting_drag_when_its_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && (pointer.phase == PointerPhase::Cancel
                || pointer.phase == PointerPhase::Up
                    && pointer.button == Some(PointerButton::Primary))
        {
            let _ = self
                .dragging
                .take_if(|dragging| dragging.is_waiting() && dragging.is_followed(pointer.pointer));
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
