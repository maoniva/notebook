use super::InterfaceModel;

/// Whether the window gained or lost the keyboard's focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFocus {
    /// The window has the keyboard's focus.
    Gained,
    /// Another window has it.
    Lost,
}

impl InterfaceModel {
    /// Whether the window has the keyboard's focus.
    #[must_use]
    pub const fn window_focused(&self) -> bool {
        self.window_focused
    }

    pub(super) const fn focus_window(&mut self, focus: WindowFocus) -> bool {
        self.window_focused = matches!(focus, WindowFocus::Gained);
        true
    }
}
