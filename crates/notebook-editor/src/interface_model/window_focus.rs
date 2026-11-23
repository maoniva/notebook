use super::{InterfaceModel, WindowFocus};

impl InterfaceModel {
    pub(super) const fn focus_window(&mut self, focus: WindowFocus) -> bool {
        self.window_focused = matches!(focus, WindowFocus::Gained);
        true
    }
}
