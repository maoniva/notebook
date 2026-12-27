use geometry::Size;
use host_apple::WindowChange;
use host_contract::{App, EventOutcome, WindowPlace};
use host_macos::parts::{named_appearance, set_window_buttons_opacity, set_window_edge_opacity};
use objc2_app_kit::NSAppearanceCustomization;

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

    pub(super) fn change_window_as_the_app_asked(&mut self) {
        let mut widened_by = 0.0;
        for change in self.host.take_window_changes() {
            match change {
                WindowChange::Grow { left, right, .. } => widened_by += left + right,
                WindowChange::ButtonsOpacity(opacity) => {
                    set_window_buttons_opacity(&self.window, opacity);
                }
                WindowChange::EdgeOpacity(opacity) => {
                    set_window_edge_opacity(&self.window, opacity);
                }
                WindowChange::LeastSize(_) => {}
            }
        }
        if let Some(asked) = self.host.take_appearance() {
            let appearance = asked.on_platform(self.host.state().preferences.appearance);
            self.window
                .setAppearance(Some(&named_appearance(appearance)));
        }
        if widened_by <= 0.0 {
            return;
        }
        let area = self.host.state().area.size;
        let _ = self.resize(Size::new(area.width + widened_by, area.height));
    }
}
