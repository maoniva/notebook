use host_contract::{HostEvent, HostEventKind};

use crate::describing::ControlDescriptions;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::{Described, KeyboardAndWindowFocus};

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) const fn follow_window_focus(&mut self, event: &HostEvent) {
        if let HostEventKind::WindowFocus(gained) = event.kind {
            self.window_focused = gained;
        }
    }

    const fn keyboard_and_window_focus(&self) -> KeyboardAndWindowFocus {
        KeyboardAndWindowFocus {
            control: self.focus.focused(),
            window_focused: self.window_focused,
        }
    }

    pub(super) fn describe_tree_and_overlays(&self, described: Described) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        let focused = self.keyboard_and_window_focus();
        self.tree
            .describe(None, focused, described, &mut descriptions);
        self.tree
            .describe_overlays(focused, described, &mut descriptions);
        descriptions
    }
}
