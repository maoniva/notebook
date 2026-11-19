use host_contract::{App, EventOutcome, WindowPlace};
use winit::dpi::PhysicalPosition;

use super::DrivenWindow;
use crate::desktop::window_host::WindowHost;
use crate::desktop::window_placing::WindowReport;

impl<A: App> DrivenWindow<A> {
    /// What the app answered when asked where to open the window, when the window opened or at the last
    /// [`Self::launch_again`].
    pub const fn window_place_at_open(&self) -> Option<WindowPlace> {
        self.parts.window_place_at_open
    }

    pub(super) fn note_opened_place(host: &mut WindowHost<A>, place: Option<WindowPlace>) {
        let size = host.state().area.size;
        host.opened_at(place.unwrap_or(WindowPlace {
            size,
            position: None,
            maximised: false,
        }));
    }

    /// Asks the platform to move the window to `place` and give its inside that size, or to maximise it, and tells
    /// the app of the place as the platform's reports of it would. Gives what the app answered to the place.
    pub fn place_window(&mut self, place: WindowPlace) -> EventOutcome {
        if !place.maximised && place.size != self.state().area.size {
            self.resize(place.size);
        }
        if let Some(position) = place.position {
            self.parts
                .window
                .set_outer_position(PhysicalPosition::new(position.x, position.y).into());
        }
        self.parts.window.set_maximized(place.maximised);
        let report = WindowReport {
            position: place.position,
            maximised: place.maximised,
        };
        self.parts.host.report_window(report, self.parts.time);
        self.end_turn();
        EventOutcome::Handled
    }
}
