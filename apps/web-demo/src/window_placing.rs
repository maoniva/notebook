use geometry::Size;
use host_contract::{App, HostEventKind, HostTime, ScreenPosition, WindowGrowth, WindowPlace};

use super::window_host::WindowHost;

/// Where the platform says the window is, apart from its size, which comes with the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowReport {
    /// Where the top left corner of the window's frame is on the screen, in device pixels, or `None` where the
    /// platform does not tell, as on Wayland.
    pub position: Option<ScreenPosition>,
    /// Whether the window is maximised.
    pub maximised: bool,
    /// Whether the window fills the screen.
    pub full_screen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowPlacing {
    before_maximised: Option<(Size, Option<ScreenPosition>)>,
    sent: Option<WindowPlace>,
}

impl<A: App> WindowHost<A> {
    /// Notes that the window was opened at `place`, so that while it opens maximised it reports the size and
    /// position it returns to.
    pub const fn opened_at(&mut self, place: WindowPlace) {
        self.placing.before_maximised = Some((place.size, place.position));
    }

    /// Tells the app where the window is, with the surface's size, if that changed its place. The window reports it
    /// after every move and after every resize, once [`Self::resize`] has told the app of the new surface.
    ///
    /// While the window is maximised, the place keeps the size and position it had before, which it returns to.
    ///
    /// It tells the app whether it can grow the window, and on which side, when that changed: on neither side while
    /// the window is maximised or fills the screen, on the right only where the platform does not tell a program
    /// where its window is, as on Wayland, since there it cannot move it either, and on either side otherwise.
    pub fn report_window(&mut self, report: WindowReport, now: HostTime) {
        self.follow_window_growth(window_growth(report), now);
        let size = self.state().area.size;
        if !report.maximised {
            self.placing.before_maximised = Some((size, report.position));
        }
        let (size, position) = self
            .placing
            .before_maximised
            .unwrap_or((size, report.position));
        let place = WindowPlace {
            size,
            position,
            maximised: report.maximised,
        };
        if self.placing.sent == Some(place) {
            return;
        }
        self.placing.sent = Some(place);
        self.deliver(now, HostEventKind::WindowPlaced(place));
    }
}

const fn window_growth(report: WindowReport) -> WindowGrowth {
    if report.maximised || report.full_screen {
        WindowGrowth::Never
    } else if report.position.is_some() {
        WindowGrowth::EitherSide
    } else {
        WindowGrowth::RightSide
    }
}
