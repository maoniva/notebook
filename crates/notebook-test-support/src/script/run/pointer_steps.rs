use geometry::Point;
use host_contract::{EventOutcome, ModifierKey, Modifiers};

use super::ScriptRun;
use crate::script::pointer_place::{PointerPlace, PointerStep};
use crate::script::script_host::MousePhase;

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
            PointerStep::Move => self.host.send_mouse(MousePhase::Move, point, none),
            PointerStep::Press => self.host.send_mouse(MousePhase::Press, point, none),
            PointerStep::Release => self.host.send_mouse(MousePhase::Release, point, none),
            PointerStep::Click | PointerStep::ShiftClick => {
                let held = if pointer_step == PointerStep::ShiftClick {
                    shift
                } else {
                    none
                };
                let pressed = self.host.send_mouse(MousePhase::Press, point, held);
                self.host.send_mouse(MousePhase::Release, point, held);
                pressed
            }
            PointerStep::RightClick => {
                let pressed = self
                    .host
                    .send_mouse(MousePhase::SecondaryPress, point, none);
                self.host
                    .send_mouse(MousePhase::SecondaryRelease, point, none);
                pressed
            }
        })
    }

    fn point_of(&self, place: PointerPlace) -> Result<Point, String> {
        match place {
            PointerPlace::At(point) => Ok(point),
            PointerPlace::OnControlFor(name) => self
                .host
                .app()
                .drawn_controls()
                .into_iter()
                .find(|(action_name, _)| *action_name == name)
                .map(|(_, rect)| {
                    Point::new(
                        rect.origin.x + rect.size.width / 2.0,
                        rect.origin.y + rect.size.height / 2.0,
                    )
                })
                .ok_or_else(|| {
                    format!("expected a control for \"{name}\" in the last frame, but it drew none")
                }),
        }
    }
}
