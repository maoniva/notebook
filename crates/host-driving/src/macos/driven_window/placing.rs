use geometry::Size;
use host_apple::WindowChange;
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

    /// Widens the window's inside at once by every growth the app asked for since the last call, and tells the app, as
    /// the host's window does once its spring settles. The window stays in the region it opened in, so a growth on the
    /// left widens it on the right. A least size the app asked for is left, since a script sizes the window itself.
    pub(super) fn grow_as_the_app_asked(&mut self) {
        let widened_by: f32 = self
            .host
            .take_window_changes()
            .into_iter()
            .map(|change| match change {
                WindowChange::Grow { left, right, .. } => left + right,
                WindowChange::LeastSize(_) => 0.0,
            })
            .sum();
        if widened_by <= 0.0 {
            return;
        }
        let area = self.host.state().area.size;
        let _ = self.resize(Size::new(area.width + widened_by, area.height));
    }
}
