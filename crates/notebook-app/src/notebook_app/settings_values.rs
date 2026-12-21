use notebook_settings::SettingsInEffect;
use reactive_values::{Derived, Reactive, Readable, derived};

use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct SettingsValues {
    pub(super) in_effect: Reactive<Option<SettingsInEffect>>,
    pub(super) text_size: Derived<Option<u16>>,
}

impl SettingsValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let in_effect = Reactive::new("settings in effect", shell.settings_in_effect().cloned());
        Self {
            in_effect,
            text_size: derived("text size", move || {
                in_effect.with(|settings| settings.as_ref().map(|settings| settings.text_size))
            }),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.in_effect.set_when_changed(
            |held| held.as_ref() == shell.settings_in_effect(),
            || shell.settings_in_effect().cloned(),
        );
    }
}
