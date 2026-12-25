use geometry::Size;
use host_contract::{App, Appearance, HostEventKind, HostTime};

use super::WindowHost;

/// A change to the window that the app asked for, in pixels, which the window makes at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowChange {
    /// The least size of the window's inside. A window under it is enlarged to it.
    LeastSize(Size),
    /// Widen the window's inside by `left` on its left and `right` on its right, keeping the rest where it is on the
    /// screen.
    Grow {
        /// How far the left edge moves out.
        left: f32,
        /// How far the right edge moves out.
        right: f32,
    },
    /// Draw the window's frame in this appearance.
    Appearance(Appearance),
}

impl<A: App> WindowHost<A> {
    /// The changes to the window the app asked for since the last call, in order, for the window to make.
    pub fn take_window_changes(&mut self) -> Vec<WindowChange> {
        std::mem::take(&mut self.window_changes)
    }

    pub(crate) fn follow_window_growth(
        &mut self,
        growth: host_contract::WindowGrowth,
        now: HostTime,
    ) {
        if growth == self.state.abilities.window_growth {
            return;
        }
        self.state.abilities.window_growth = growth;
        self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
    }
}
