use host_contract::{HostEvent, HostEventKind, PointerButton, PointerId, PointerPhase};

/// The button whose press each pointer holds, among the primary button and those that went down while the spelling bar
/// was open.
///
/// The bar takes each button of a mouse as the primary one, so each is let go as the primary one too. A mouse holds one
/// press at a time: another button that goes down or up meanwhile leaves the press going, and the primary button's own
/// press takes the place of another button's.
#[derive(Clone, Debug, Default)]
pub struct ButtonsTakenAsPrimary {
    held: Vec<(PointerId, PointerButton)>,
}

impl ButtonsTakenAsPrimary {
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
            self.forget(pointer.pointer);
        }
        let Some(button) = pointer.button else {
            return event;
        };
        let press = (pointer.pointer, button);
        let was_held = self.held.contains(&press);
        self.held.retain(|held| *held != press);
        let taken = match pointer.phase {
            PointerPhase::Down if button == PointerButton::Primary => {
                self.forget(pointer.pointer);
                true
            }
            PointerPhase::Down => each_button_is_primary && !self.holds_a_press(pointer.pointer),
            PointerPhase::Up => was_held,
            _ => false,
        };
        if taken && pointer.phase == PointerPhase::Down {
            self.held.push(press);
        }
        if taken {
            pointer.button = Some(PointerButton::Primary);
        }
        event
    }

    fn holds_a_press(&self, pointer: PointerId) -> bool {
        self.held.iter().any(|(holder, _)| *holder == pointer)
    }

    fn forget(&mut self, pointer: PointerId) {
        self.held.retain(|(holder, _)| *holder != pointer);
    }
}
