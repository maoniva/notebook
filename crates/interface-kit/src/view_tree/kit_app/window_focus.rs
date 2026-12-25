use host_contract::{HostEvent, HostEventKind};

use crate::describing::ControlDescriptions;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::{KeyboardAndWindowFocus, Node};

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

    pub(super) fn describe_tree_and_overlays(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        let focused = self.keyboard_and_window_focus();
        self.tree.describe(None, focused, &mut descriptions);
        self.tree.describe_overlays(focused, &mut descriptions);
        descriptions
    }

    pub(super) fn describe_topmost_overlay_of_views(&self) -> Option<ControlDescriptions> {
        let topmost = self.open_overlays_of_views().pop()?;
        Some(self.describe_views_of_overlay(topmost))
    }

    pub(super) fn describe_open_overlay_at(&self, path: u64) -> Option<ControlDescriptions> {
        let open = self.tree.open_overlay_at(path)?;
        Some(self.describe_views_of_overlay(open))
    }

    fn describe_views_of_overlay(&self, overlay: &Node<A>) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        overlay.describe(None, self.keyboard_and_window_focus(), &mut descriptions);
        descriptions
    }
}
