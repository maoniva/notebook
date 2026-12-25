use std::sync::Arc;

use interface_kit::{LeafSharedState, current_event_time};
use notebook_drawing::TypeSettings;
use notebook_settings::SettingsInEffect;
use notebook_settings_pane::{SettingsPaneProps, ShownSettings};
use reactive_values::{Derived, Reactive, Readable, derived};

use super::appearance_preview_leaf::{
    AppearancePreviewProps, SettingsPaneWithAppearancePreviewProps,
};
use super::host_values::HostValues;
use crate::appearance_preview::AppearancePreviewPart;
use crate::shell::{NotebookShell, type_settings_in};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LayoutSettings {
    type_settings: TypeSettings,
    text_width: u32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SettingsValues {
    pub(super) in_effect: Reactive<Option<SettingsInEffect>>,
    pub(super) layout_settings: Derived<Option<LayoutSettings>>,
    in_settings_pane: Reactive<Option<Arc<ShownSettings>>>,
    today: Reactive<i32>,
    part_in_appearance_preview: Reactive<AppearancePreviewPart>,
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
                    })
                })
            }),
            in_settings_pane: Reactive::new(
                "settings in the settings pane",
                shell.settings_in_settings_pane().cloned(),
            ),
            today: Reactive::new("today", shell.today_at(current_event_time())),
            part_in_appearance_preview: Reactive::new(
                "part in the appearance preview",
                shell.part_in_appearance_preview(),
            ),
        }
    }

    pub(super) const fn settings_pane_with_appearance_preview_props(
        self,
        custom_note_date_format: Reactive<Option<String>>,
        shell: LeafSharedState<NotebookShell>,
        host: HostValues,
    ) -> SettingsPaneWithAppearancePreviewProps {
        SettingsPaneWithAppearancePreviewProps {
            pane: SettingsPaneProps {
                settings: self.in_settings_pane,
                custom_note_date_format,
                today: self.today,
                primary_pointer: host.primary_pointer,
            },
            appearance_preview: AppearancePreviewProps {
                shell,
                settings: self.in_settings_pane,
                part: self.part_in_appearance_preview,
                room: host.appearance_preview_room,
            },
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
        self.part_in_appearance_preview
            .set(shell.part_in_appearance_preview());
        self.today.set(shell.today_at(current_event_time()));
    }
}
