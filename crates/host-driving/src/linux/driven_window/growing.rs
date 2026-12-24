use geometry::{device_pixels_covering, pixels_from_f64};
use host_contract::App;
use host_linux::{SurfaceSize, WindowChange};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    pub(super) fn tell_app_of_growths(&mut self, growths: &[WindowChange]) {
        let widened_by: f32 = growths
            .iter()
            .map(|change| match change {
                WindowChange::Grow { left, right } => left + right,
                WindowChange::LeastSize(_) | WindowChange::Appearance(_) => 0.0,
            })
            .sum();
        if widened_by <= 0.0 {
            return;
        }
        let surface = self.parts.host.surface();
        let device_scale = pixels_from_f64(surface.scale_factor);
        let widened = SurfaceSize {
            width: surface.width + device_pixels_covering(widened_by, device_scale),
            ..surface
        };
        let _ = self.parts.host.resize(widened, self.parts.time);
        self.end_turn();
    }
}
