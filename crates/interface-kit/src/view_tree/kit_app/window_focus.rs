use host_contract::{HostEvent, HostEventKind};

use crate::describing::{ControlDescriptions, ControlState};
use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) const fn follow_window_focus(&mut self, event: &HostEvent) {
        if let HostEventKind::WindowFocus(gained) = event.kind {
            self.window_focused = gained;
        }
    }

    pub(super) fn leave_plain_without_window_focus(&self, descriptions: &mut ControlDescriptions) {
        let focused = self.focus.focused();
        if self.window_focused || !self.tree.described_focused_with_window(focused) {
            return;
        }
        descriptions.edit(|description| {
            if description.id == focused {
                description.states = description.states.without(ControlState::Focused);
            }
        });
    }
}
