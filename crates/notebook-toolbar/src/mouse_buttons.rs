use host_contract::{HostEvent, HostEventKind, PointerButton, PointerId, PointerPhase};

/// The mouse's buttons other than the primary one that went down while the spelling bar was open and are still down.
///
/// The bar takes each as the primary one, so each is let go as the primary one too.
#[derive(Clone, Debug, Default)]
pub struct ButtonsTakenAsPrimary {
    held: Vec<(PointerId, PointerButton)>,
}

impl ButtonsTakenAsPrimary {
    /// `event` with the primary button in place of the one it is of, when that goes down while `each_button_is_primary`
    /// or is let go after it went down so.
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
            self.held.retain(|(holder, _)| *holder != pointer.pointer);
        }
        let Some(button) = pointer
            .button
            .filter(|button| *button != PointerButton::Primary)
        else {
            return event;
        };
        let press = (pointer.pointer, button);
        let was_held = self.held.contains(&press);
        self.held.retain(|held| *held != press);
        let goes_down = pointer.phase == PointerPhase::Down && each_button_is_primary;
        if goes_down {
            self.held.push(press);
        }
        if goes_down || (pointer.phase == PointerPhase::Up && was_held) {
            pointer.button = Some(PointerButton::Primary);
        }
        event
    }
}
