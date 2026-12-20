use geometry::Insets;
use host_contract::{App, EventOutcome, HostEventKind, WindowGrowth};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// Puts the window into full screen, as the macOS host reports it: no title bar over the app area, no window
    /// buttons there, and a window that cannot grow. The app area keeps its size, so a test that needs the screen's
    /// gives it.
    ///
    /// Gives `None`, and changes nothing, for a window with no buttons of its own over the app area.
    pub fn enter_full_screen(&mut self) -> Option<EventOutcome> {
        self.state.area.window_buttons?;
        let mut full_screen = self.state.clone();
        full_screen.area.covered = Insets::ZERO;
        full_screen.area.window_buttons = None;
        full_screen.abilities.window_growth = WindowGrowth::Never;
        self.state_before_full_screen = Some(std::mem::replace(&mut self.state, full_screen));
        Some(self.deliver(HostEventKind::StateChanged(self.state.clone())))
    }

    /// Takes the window out of full screen, giving it back what [`Self::enter_full_screen`] took away, or gives
    /// `None` when it is not in full screen.
    pub fn leave_full_screen(&mut self) -> Option<EventOutcome> {
        let before = self.state_before_full_screen.take()?;
        self.state.area.covered = before.area.covered;
        self.state.area.window_buttons = before.area.window_buttons;
        self.state.abilities.window_growth = before.abilities.window_growth;
        Some(self.deliver(HostEventKind::StateChanged(self.state.clone())))
    }
}
