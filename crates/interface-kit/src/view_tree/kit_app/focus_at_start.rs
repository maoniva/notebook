use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn with_focus_started(mut self) -> Self {
        self.start_focus_once_described();
        self
    }

    pub(super) fn start_focus_once_described(&mut self) {
        if self.focus.focused_at_start().is_some() {
            return;
        }
        if let Some(control) = self.tree.focused_at_start() {
            self.focus.start_on(control);
        }
    }
}
