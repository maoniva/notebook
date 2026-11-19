use geometry::Point;
use host_contract::{EventOutcome, ModifierKey, Modifiers, PointerPhase};

use super::ScriptRun;
use crate::script::steps::PointerStep;

impl ScriptRun {
    pub(super) fn use_mouse(&mut self, pointer_step: PointerStep, point: Point) -> EventOutcome {
        let none = Modifiers::NONE;
        let shift = Modifiers::NONE.with(ModifierKey::Shift);
        match pointer_step {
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
        }
    }
}
