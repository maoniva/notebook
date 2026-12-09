use geometry::Point;
use host_contract::{EventOutcome, ModifierKey, Modifiers};

use super::ScriptRun;
use crate::script::mouse_leave_and_cancel_steps::MouseLeaveOrCancel;
use crate::script::mouse_phase::MousePhase;
use crate::script::pointer_place::{PointerPlace, PointerStep};

impl ScriptRun {
    pub(super) fn leave_or_cancel_mouse(
        &mut self,
        step: MouseLeaveOrCancel,
        at: Point,
    ) -> Result<EventOutcome, String> {
        self.host.send_mouse_leave_or_cancel(step, at)
    }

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
            PointerStep::RightPress => {
                self.host
                    .send_mouse(MousePhase::SecondaryPress, point, none)
            }
            PointerStep::RightRelease => {
                self.host
                    .send_mouse(MousePhase::SecondaryRelease, point, none)
            }
            PointerStep::MiddlePress => self.host.send_mouse(MousePhase::MiddlePress, point, none),
            PointerStep::MiddleRelease => {
                self.host.send_mouse(MousePhase::MiddleRelease, point, none)
            }
        })
    }

    fn point_of(&self, place: PointerPlace) -> Result<Point, String> {
        match place {
            PointerPlace::At(point) => Ok(point),
            PointerPlace::OnControlFor(name) => self
                .described_control_rect(name)
                .map(|rect| {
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
