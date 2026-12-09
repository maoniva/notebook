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

impl MousePhase {
    /// The phase and the button of a press or a release, or none for a move.
    #[must_use]
    pub const fn pressed_or_released(self) -> Option<(PointerPhase, PointerButton)> {
        Some(match self {
            Self::Move => return None,
            Self::Press => (PointerPhase::Down, PointerButton::Primary),
            Self::Release => (PointerPhase::Up, PointerButton::Primary),
            Self::SecondaryPress => (PointerPhase::Down, PointerButton::Secondary),
            Self::SecondaryRelease => (PointerPhase::Up, PointerButton::Secondary),
            Self::MiddlePress => (PointerPhase::Down, PointerButton::Middle),
            Self::MiddleRelease => (PointerPhase::Up, PointerButton::Middle),
        })
    }
}
