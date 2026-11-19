use geometry::Point;
use host_contract::{
    App, EventOutcome, HitKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerKind,
    PointerPhase, PointerShape,
};
use notebook_model::Selection;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn handle_pointer(&mut self, pointer: PointerEvent, time: HostTime) -> EventOutcome {
        if pointer.kind != PointerKind::Mouse {
            return EventOutcome::Ignored;
        }
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                self.show_pointer_shape(pointer.position);
                EventOutcome::Handled
            }
            PointerPhase::Down if primary && !self.platform_runs_selection_gestures() => {
                self.place_caret(pointer.position, time)
            }
            PointerPhase::Up if primary => EventOutcome::Handled,
            _ => EventOutcome::Ignored,
        }
    }

    fn platform_runs_selection_gestures(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.handles_selection_gestures)
    }

    fn place_caret(&mut self, point: Point, time: HostTime) -> EventOutcome {
        let Some(position) = self
            .placing_caret()
            .and_then(|placing| placing.text_position_at(point))
        else {
            return EventOutcome::Ignored;
        };
        self.selection = Some(Selection::caret(position));
        self.caret_goal = None;
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(false);
        EventOutcome::Handled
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
