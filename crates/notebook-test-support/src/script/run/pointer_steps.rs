use geometry::Point;
use host_contract::{EventOutcome, ModifierKey, Modifiers, PointerPhase};

use super::ScriptRun;
use crate::script::pointer_place::{PointerPlace, PointerStep};

impl ScriptRun {
    pub(super) fn use_mouse(
        &mut self,
        pointer_step: PointerStep,
        place: PointerPlace,
    ) -> Result<EventOutcome, String> {
        let point = self.point_of(place)?;
        let none = Modifiers::NONE;
        let shift = Modifiers::NONE.with(ModifierKey::Shift);
        Ok(match pointer_step {
            PointerStep::Move => self.host.send_mouse(PointerPhase::Move, point, none),
            PointerStep::Press => self.host.send_mouse(PointerPhase::Down, point, none),
            PointerStep::Release => self.host.send_mouse(PointerPhase::Up, point, none),
            PointerStep::Click | PointerStep::ShiftClick => {
                let held = if pointer_step == PointerStep::ShiftClick {
                    shift
                } else {
                    none
                };
                let pressed = self.host.send_mouse(PointerPhase::Down, point, held);
                self.host.send_mouse(PointerPhase::Up, point, held);
                pressed
            }
        })
    }

    fn point_of(&self, place: PointerPlace) -> Result<Point, String> {
        match place {
            PointerPlace::At(point) => Ok(point),
            PointerPlace::OnControlFor(row) => self
                .host
                .app()
                .drawn_controls()
                .into_iter()
                .find(|(action_name, _)| *action_name == row.name)
                .map(|(_, rect)| {
                    Point::new(
                        rect.origin.x + rect.size.width / 2.0,
                        rect.origin.y + rect.size.height / 2.0,
                    )
                })
                .ok_or_else(|| {
                    format!(
                        "expected a control for \"{}\" in the last frame, but it drew none",
                        row.name
                    )
                }),
        }
    }
}
