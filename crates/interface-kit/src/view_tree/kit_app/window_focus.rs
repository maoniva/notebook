use host_contract::{HostEvent, HostEventKind};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::DescribedFocusState;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) const fn follow_window_focus(&mut self, event: &HostEvent) {
        if let HostEventKind::WindowFocus(gained) = event.kind {
            self.window_focused = gained;
        }
    }

    pub(super) const fn described_focus(&self) -> DescribedFocusState {
        DescribedFocusState {
            control: self.focus.focused(),
            window_focused: self.window_focused,
        }
    }
}
