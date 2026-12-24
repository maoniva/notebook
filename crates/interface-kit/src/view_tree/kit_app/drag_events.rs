use host_contract::{HostEvent, HostEventKind, HostTime, PointerEvent, PointerPhase};

use crate::kit_scroller::PressedMove;
use crate::view_tree::dragging::{BegunDrag, HoldingDrag, WaitingDrag};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::ends_press;
use crate::view_tree::view::DragStart;

fn moves_or_lifts(pointer: &PointerEvent) -> bool {
    match pointer.phase {
        PointerPhase::Move | PointerPhase::Enter => true,
        PointerPhase::Up => ends_press(pointer),
        PointerPhase::Down | PointerPhase::Leave | PointerPhase::Cancel => false,
    }
}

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
        let Some(dragging) = self
            .dragging
            .take_if(|dragging| dragging.is_followed(pointer.pointer))
        else {
            return false;
        };
        let held = match dragging {
            BegunDrag::Waiting(drag) => self.follow_waiting_drag(drag, pointer, time),
            BegunDrag::Holding(mut drag) => {
                if moves_or_lifts(pointer) {
                    drag.follow(pointer.position, time);
                }
                Some(drag)
            }
        };
        let Some(drag) = held else {
            return false;
        };
        match pointer.phase {
            PointerPhase::Up if ends_press(pointer) => {
                if let Some(action) = drag.release() {
                    self.requests.send(action);
                }
                self.show_views_of_hovered_row(Some(pointer.position));
            }
            PointerPhase::Cancel => {
                drag.cancel();
                self.tree.show_views_of_hovered_row(None);
            }
            _ => {
                self.dragging = Some(BegunDrag::Holding(drag));
                if pointer.phase == PointerPhase::Leave {
                    self.tree.show_views_of_hovered_row(None);
                }
            }
        }
        true
    }

    fn follow_waiting_drag(
        &mut self,
        mut drag: WaitingDrag<A>,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<HoldingDrag<A>> {
        if pointer.phase == PointerPhase::Cancel {
            return None;
        }
        if !moves_or_lifts(pointer) {
            self.dragging = Some(BegunDrag::Waiting(drag));
            return None;
        }
        match drag.follow(pointer.position, time) {
            PressedMove::TooShort => {
                self.dragging = Some(BegunDrag::Waiting(drag));
                None
            }
            PressedMove::Along => {
                self.cancel_what_the_pointer_began(pointer, time);
                Some(drag.hold())
            }
            PressedMove::Across => None,
        }
    }

    pub(super) fn cancel_drag_when_its_press_ends(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && ends_press(pointer)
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
