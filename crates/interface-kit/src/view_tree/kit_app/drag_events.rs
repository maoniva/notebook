use host_contract::{HostTime, PointerButton, PointerEvent, PointerPhase};

use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_drag(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        let Some(dragging) = &mut self.dragging else {
            return false;
        };
        if !self.tree.holds_drag_of(dragging.value()) {
            self.dragging = None;
            return false;
        }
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
                self.tree
                    .show_views_of_hovered_row(Some(pointer.position), false);
            }
            PointerPhase::Cancel => {
                if let Some(dragging) = self.dragging.take() {
                    dragging.cancel();
                }
                self.tree.show_views_of_hovered_row(None, false);
            }
            PointerPhase::Leave => self.tree.show_views_of_hovered_row(None, false),
            PointerPhase::Up | PointerPhase::Down => {}
        }
        true
    }
}
