use host_contract::PointerButton;

/// Which button the mouse's main button stands for: the secondary one from a press with the Control key held to its
/// release, whether or not the key is held still, and the primary one otherwise.
#[derive(Debug, Default)]
pub struct MainButton {
    pressed_with_control: bool,
}

impl MainButton {
    /// Takes a press, and says which button is pressed.
    pub const fn pressed(&mut self, with_control: bool) -> PointerButton {
        self.pressed_with_control = with_control;
        self.stands_for()
    }

    /// Takes the release of the last press, and says which button is released.
    pub const fn released(&mut self) -> PointerButton {
        let released = self.stands_for();
        self.pressed_with_control = false;
        released
    }

    const fn stands_for(&self) -> PointerButton {
        if self.pressed_with_control {
            PointerButton::Secondary
        } else {
            PointerButton::Primary
        }
    }
}
