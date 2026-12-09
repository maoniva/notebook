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
