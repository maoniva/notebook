use geometry::Insets;
use host_contract::{App, AppArea, EventOutcome, HostAbilities, HostState, WindowGrowth};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// Puts the window into full screen, as the macOS host reports it: no title bar over the app area, no window
    /// buttons there, and a window that cannot grow. The app area keeps its size, so a test that needs the screen's
    /// gives it.
    ///
    /// Gives `None`, and changes nothing, for a window with no buttons of its own over the app area.
    pub fn enter_full_screen(&mut self) -> Option<EventOutcome> {
        let state = self.state.clone();
        state.area.window_buttons?;
        self.state_before_full_screen = Some(state.clone());
        Some(self.set_state(HostState {
            area: AppArea {
                covered: Insets::ZERO,
                window_buttons: None,
                ..state.area
            },
            abilities: HostAbilities {
                window_growth: WindowGrowth::Never,
                ..state.abilities
            },
            ..state
        }))
    }

    /// Takes the window out of full screen, giving it back what [`Self::enter_full_screen`] took away, or gives
    /// `None` when it is not in full screen.
    pub fn leave_full_screen(&mut self) -> Option<EventOutcome> {
        let before = self.state_before_full_screen.take()?;
        let state = self.state.clone();
        Some(self.set_state(HostState {
            area: AppArea {
                covered: before.area.covered,
                window_buttons: before.area.window_buttons,
                ..state.area
            },
            abilities: HostAbilities {
                window_growth: before.abilities.window_growth,
                ..state.abilities
            },
            ..state
        }))
    }
}
