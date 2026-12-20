use host_contract::{HostTime, PointerButton, PointerEvent, PointerPhase};

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_drag(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        if (self.dragging.as_ref())
            .is_some_and(|dragging| !self.views_hold_drag_of(dragging.value()))
        {
            self.dragging = None;
        }
        let Some(dragging) = &mut self.dragging else {
            return false;
        };
        if !dragging.is_followed(pointer.pointer) {
            return false;
        }
        match pointer.phase {
            PointerPhase::Move | PointerPhase::Enter => dragging.move_to(pointer.position, time),
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                if let Some(dragging) = self.dragging.take() {
                    let action = dragging.release(pointer.position, time);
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
}
