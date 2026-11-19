use geometry::{Point, whole_pixels_at_most};
use host_contract::{
    App, EventOutcome, HitKind, HostRequest, HostTime, PointerButton, PointerEvent, PointerKind,
    PointerPhase, PointerShape,
};
use notebook_view::NotebookView;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn handle_pointer(&mut self, pointer: PointerEvent, time: HostTime) -> EventOutcome {
        if let Some(outcome) = self.toolbar_takes_pointer(&pointer, time) {
            return outcome;
        }
        if let Some(outcome) = self.new_note_control_takes_pointer(&pointer, time) {
            return outcome;
        }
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
            PointerPhase::Down if primary => {
                self.end_composition_for_own_change();
                match self.checkbox_at(pointer.position) {
                    Some(block) => self.check_by_press(block, time),
                    None if !self.platform_runs_selection_gestures() => {
                        self.start_selecting(pointer.position, pointer.modifiers, time)
                    }
                    None => EventOutcome::Ignored,
                }
            }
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

    pub(super) fn kind_of_hit(&self, point: Point) -> HitKind {
        if self.toolbar_contains(point)
            || self.new_note_control_contains(point)
            || self.checkbox_at(point).is_some()
        {
            return HitKind::Control;
        }
        let over_a_block = self.drawn_blocks.iter().any(|placed| {
            let viewport_offset = self.view.as_ref().map_or(0, NotebookView::viewport_offset);
            let top = placed.block_top.saturating_sub(viewport_offset);
            let bottom =
                (placed.block_top + u64::from(placed.height)).saturating_sub(viewport_offset);
            let y = u64::try_from(whole_pixels_at_most(point.y)).unwrap_or(0);
            (top..bottom).contains(&y)
        });
        if over_a_block {
            HitKind::Text
        } else {
            HitKind::Background
        }
    }

    pub(super) fn platform_runs_selection_gestures(&self) -> bool {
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
