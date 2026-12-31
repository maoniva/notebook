use std::sync::Arc;

use interface_kit::{VersionOnEachPlatform, current_event_time};
use notebook_drawing::TypeSettings;
use notebook_settings::SettingsInEffect;
use notebook_settings_pane::{SettingsPaneProps, ShownSettings};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::host_values::HostValues;
use crate::shell::{NotebookShell, type_settings_in};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LayoutSettings {
    type_settings: TypeSettings,
    text_width: u32,
    side_margin: u16,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SettingsValues {
    pub(super) in_effect: Reactive<Option<SettingsInEffect>>,
    pub(super) layout_settings: Derived<Option<LayoutSettings>>,
    in_settings_pane: Reactive<Option<Arc<ShownSettings>>>,
    today: Reactive<i32>,
    pub(super) sheet_versions: Reactive<VersionOnEachPlatform>,
}

impl SettingsValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        let in_effect = Reactive::new("settings in effect", shell.settings_in_effect().cloned());
        Self {
            in_effect,
            layout_settings: derived("layout settings", move || {
                in_effect.with(|settings| {
                    settings.as_ref().map(|settings| LayoutSettings {
                        type_settings: type_settings_in(settings),
                        text_width: settings.text_width,
                        side_margin: settings.side_margin,
                    })
                })
            }),
            in_settings_pane: Reactive::new(
                "settings in the settings pane",
                shell.settings_in_settings_pane().cloned(),
            ),
            today: Reactive::new("today", shell.today_at(current_event_time())),
            sheet_versions: Reactive::new(
                "settings pane sheet versions",
                shell.versions_of_settings_pane_sheet(),
            ),
        }
    }

    pub(super) const fn settings_pane_props(
        self,
        custom_note_date_format: Reactive<Option<String>>,
        host: HostValues,
    ) -> SettingsPaneProps {
        SettingsPaneProps {
            settings: self.in_settings_pane,
            custom_note_date_format,
            today: self.today,
            primary_pointer: host.primary_pointer,
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.in_effect.set_when_changed(
            |held| held.as_ref() == shell.settings_in_effect(),
            || shell.settings_in_effect().cloned(),
        );
        self.in_settings_pane.set_when_changed(
            |held| held.as_ref() == shell.settings_in_settings_pane(),
            || shell.settings_in_settings_pane().cloned(),
        );
        self.today.set(shell.today_at(current_event_time()));
        self.sheet_versions
            .set(shell.versions_of_settings_pane_sheet());
    }
}
