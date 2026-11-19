use geometry::Point;
use host_contract::{
    App, EventOutcome, HitKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerKind,
    PointerPhase, PointerShape,
};

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn handle_pointer(&mut self, pointer: PointerEvent, time: HostTime) -> EventOutcome {
        if pointer.kind != PointerKind::Mouse {
            return EventOutcome::Ignored;
        }
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if !self.drag_selection(pointer.position, time) {
                    self.show_pointer_shape(pointer.position);
                }
                EventOutcome::Handled
            }
            PointerPhase::Down if primary => match self.checkbox_at(pointer.position) {
                Some(block) => self.check_by_press(block, time),
                None if !self.platform_runs_selection_gestures() => {
                    self.start_selecting(pointer.position, pointer.modifiers, time)
                }
                None => EventOutcome::Ignored,
            },
            PointerPhase::Up if primary => {
                self.stop_selecting();
                EventOutcome::Handled
            }
            PointerPhase::Cancel => {
                self.stop_selecting();
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn platform_runs_selection_gestures(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.handles_selection_gestures)
    }

    fn show_pointer_shape(&mut self, point: Point) {
        let shape = match self.hit_kind(point) {
            HitKind::Text => PointerShape::Text,
            HitKind::Control | HitKind::Background => PointerShape::Arrow,
        };
        if self.pointer_shape.replace(shape) != Some(shape) {
            self.requests.push(HostRequest::PointerShape(shape));
        }
    }
}
