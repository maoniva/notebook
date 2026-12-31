use interface_kit::TouchOutcome;

use crate::controls_app::ControlsApp;

impl ControlsApp {
    /// How the contest of the last touch stands or ended, as [`KitApp::last_touch`](interface_kit::KitApp::last_touch) says.
    #[must_use]
    pub fn last_touch(&self) -> Option<TouchOutcome> {
        self.kit.last_touch()
    }
}
