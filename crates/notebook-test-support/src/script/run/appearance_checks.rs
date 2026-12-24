use host_contract::{Appearance, AppearanceAsked};

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn appearance_drawn_in(&self) -> Appearance {
        self.appearance_asked
            .unwrap_or_default()
            .on_platform(self.host.state().preferences.appearance)
    }

    pub(super) fn check_appearance_asked(&self, expected: AppearanceAsked) -> Result<(), String> {
        if self.appearance_asked == Some(expected) {
            return Ok(());
        }
        Err(format!(
            "expected the app to have last asked for the appearance {expected:?}, but it asked for {:?}",
            self.appearance_asked
        ))
    }
}
