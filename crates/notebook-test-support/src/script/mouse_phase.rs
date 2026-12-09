use host_contract::{PointerButton, PointerPhase};

/// What a script's mouse does: moves, or presses or releases its primary, its secondary or its middle button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MousePhase {
    /// The mouse moves.
    Move,
    /// The primary button goes down.
    Press,
    /// The primary button goes up.
    Release,
    /// The secondary button goes down, as a right-click's does.
    SecondaryPress,
    /// The secondary button goes up.
    SecondaryRelease,
    /// The middle button goes down.
    MiddlePress,
    /// The middle button goes up.
    MiddleRelease,
}

/// A mouse button going down or up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonGoing {
    /// The button is pressed.
    Down(PointerButton),
    /// The button is released.
    Up(PointerButton),
}

impl MousePhase {
    /// The button that goes down or up, or none for a move.
    #[must_use]
    pub const fn button_going(self) -> Option<ButtonGoing> {
        match self {
            Self::Move => None,
            Self::Press => Some(ButtonGoing::Down(PointerButton::Primary)),
            Self::Release => Some(ButtonGoing::Up(PointerButton::Primary)),
            Self::SecondaryPress => Some(ButtonGoing::Down(PointerButton::Secondary)),
            Self::SecondaryRelease => Some(ButtonGoing::Up(PointerButton::Secondary)),
            Self::MiddlePress => Some(ButtonGoing::Down(PointerButton::Middle)),
            Self::MiddleRelease => Some(ButtonGoing::Up(PointerButton::Middle)),
        }
    }

    /// The phase and the button of the pointer event that sends it.
    #[must_use]
    pub const fn pointer_phase_and_button(self) -> (PointerPhase, Option<PointerButton>) {
        match self.button_going() {
            None => (PointerPhase::Move, None),
            Some(ButtonGoing::Down(button)) => (PointerPhase::Down, Some(button)),
            Some(ButtonGoing::Up(button)) => (PointerPhase::Up, Some(button)),
        }
    }
}
