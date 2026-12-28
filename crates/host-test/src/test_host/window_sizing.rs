use geometry::Size;
use host_contract::App;

use super::TestHost;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct WindowSizing {
    pub(super) least: Option<Size>,
    pub(super) growths: Vec<WindowGrowthAsked>,
    pub(super) widest: Option<f32>,
    pub(super) area_to_report: Option<Size>,
}

/// One growth of the window the app asked for, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowGrowthAsked {
    /// How far the app asked the left edge to move out.
    pub left: f32,
    /// How far the app asked the right edge to move out.
    pub right: f32,
}

pub(super) fn check_window_chrome_opacity(opacity: f32) {
    assert!(
        (0.0..=1.0).contains(&opacity),
        "the app asked for the window's own buttons or its edge at an opacity of {opacity}, outside 0 to 1"
    );
}

impl<A: App> TestHost<A> {
    /// The least size of the window's inside the app last asked for, or `None` before it asked for one.
    pub const fn least_window_size(&self) -> Option<Size> {
        self.window_size.least
    }

    /// Every growth of the window the app asked for since the last call, in order.
    pub fn take_window_growths(&mut self) -> Vec<WindowGrowthAsked> {
        std::mem::take(&mut self.window_size.growths)
    }

    /// The widest the app area may grow to when the app asks, as the screen's width bounds a window's, or `None`
    /// for no bound. It changes nothing now: a growth or a least size is cut to it from the next.
    pub const fn set_widest_area(&mut self, widest: Option<f32>) {
        self.window_size.widest = widest;
    }

    fn area_now(&self) -> Size {
        self.window_size
            .area_to_report
            .unwrap_or(self.state.area.size)
    }

    fn widen_area_to(&mut self, width: f32, height: f32) {
        let now = self.area_now();
        let width = self
            .window_size
            .widest
            .map_or(width, |widest| width.min(widest.max(now.width)));
        if width > now.width || height > now.height {
            self.window_size.area_to_report =
                Some(Size::new(width.max(now.width), height.max(now.height)));
        }
    }

    pub(super) const fn keep_least_window_size(&mut self, least: Size) {
        self.window_size.least = Some(least);
    }

    pub(super) fn grow_window(&mut self, left: f32, right: f32) {
        let growth = self.state.abilities.window_growth;
        assert!(
            growth != host_contract::WindowGrowth::Never,
            "the app asked to grow the window of a host that cannot grow it"
        );
        assert!(
            left == 0.0 || growth == host_contract::WindowGrowth::EitherSide,
            "the app asked to grow the window on its left side of a host that grows it only on the right"
        );
        assert!(
            left >= 0.0 && right >= 0.0,
            "the app asked to grow the window by {left} on the left and {right} on the right, below 0"
        );
        self.window_size
            .growths
            .push(WindowGrowthAsked { left, right });
        let now = self.area_now();
        self.widen_area_to(now.width + left + right, now.height);
    }
}
