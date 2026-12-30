use std::collections::HashMap;

use host_contract::{HostEvent, HostEventKind, PointerButton, PointerId, PointerPhase};

/// The button whose press each pointer holds: the primary button, or another that went down while the spelling bar was
/// open.
///
/// The bar takes each button of a mouse as the primary one, so each is let go as the primary one too. A mouse holds one
/// press at a time: another button that goes down or up meanwhile is itself and leaves the press going, and the primary
/// button's own press takes the place of another button's. A press whose release never came is held until the same
/// button or the primary one goes down again, or the pointer is cancelled.
#[derive(Clone, Debug, Default)]
pub struct HeldMouseButtons {
    held: HashMap<PointerId, PointerButton>,
}

impl HeldMouseButtons {
    /// `event` with the primary button in place of the one it is of, when that goes down while `each_button_is_primary`
    /// and its pointer holds no press, or is let go after it went down so.
    #[must_use]
    pub fn with_primary_button(
        &mut self,
        mut event: HostEvent,
        each_button_is_primary: bool,
    ) -> HostEvent {
        let HostEventKind::Pointer(pointer) = &mut event.kind else {
            return event;
        };
        if pointer.phase == PointerPhase::Cancel {
            self.held.remove(&pointer.pointer);
        }
        let Some(button) = pointer.button else {
            return event;
        };
        let was_held = self.held.get(&pointer.pointer) == Some(&button);
        if was_held {
            self.held.remove(&pointer.pointer);
        }
        let goes_down_as_primary = pointer.phase == PointerPhase::Down
            && (button == PointerButton::Primary
                || (each_button_is_primary && !self.held.contains_key(&pointer.pointer)));
        if goes_down_as_primary {
            self.held.insert(pointer.pointer, button);
        }
        if goes_down_as_primary || (pointer.phase == PointerPhase::Up && was_held) {
            pointer.button = Some(PointerButton::Primary);
        }
        event
    }
}
