use geometry::Size;
use host_contract::{App, EventOutcome, WindowPlace};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    /// Gives the window's inside the size of `place` and tells the app of the place, as the window's delegate does
    /// when the window moves, resizes or zooms. The window stays in the region it opened in, so the position is
    /// reported as asked and not applied. Gives what the app answered to the place.
    pub fn place_window(&mut self, place: WindowPlace) -> EventOutcome {
        if place.size != self.host.state().area.size {
            let _ = self.resize(place.size);
        }
        let outcome = self.host.report_window_place(place, self.time);
        self.follow_app();
        outcome
    }

    /// What the app answered when asked where to open the window, before the window was made.
    pub const fn window_place_at_open(&self) -> Option<WindowPlace> {
        self.taking.window_place_at_open
    }

    pub(super) fn report_window_place(&mut self, size: Size) {
        let place = self.taking.window_place_at_open.unwrap_or(WindowPlace {
            size,
            position: None,
            maximised: false,
        });
        let _ = self.host.report_window_place(place, self.time);
    }
}
