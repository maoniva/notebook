use notebook_model::SettingValue;
use notebook_settings::{SettingChange, SettingsHolder, TEXT_SIZE};

use super::applying::Applying;
use super::{Action, InterfaceModel, LoadedNotebook};
use crate::actions::TextSizeChange;
use crate::caret_movement::SelectionWithCaretGoal;

/// Gives back the change to the settings `action` names, as `SetSetting`, `ClearSetting` and
/// `KeepSettingOnThisDevice` do, and says whether it named one.
pub fn give_setting_change(
    action: Action,
    applying: &mut Applying<'_, impl LoadedNotebook>,
) -> bool {
    let change = match action {
        Action::SetSetting {
            holder,
            setting,
            value,
            settled,
        } => SettingChange::Set {
            holder,
            setting,
            value,
            settled,
        },
        Action::ClearSetting { holder, setting } => SettingChange::Clear { holder, setting },
        Action::KeepSettingOnThisDevice { setting, kept } => {
            SettingChange::KeepOnThisDevice { setting, kept }
        }
        _ => return false,
    };
    applying.change_setting(change);
    true
}

impl InterfaceModel {
    pub(super) fn change_text_size(
        &mut self,
        change: TextSizeChange,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(settings) = applying.settings() else {
            return true;
        };
        let notebook_holder = self.current_notebook.map(SettingsHolder::Notebook);
        let holder = notebook_holder
            .filter(|&holder| settings.holds_value(holder, &TEXT_SIZE))
            .unwrap_or(SettingsHolder::Library);
        let range = TEXT_SIZE.number_range().unwrap_or(i64::MIN..=i64::MAX);
        let text_size = i64::from(settings.in_effect_in(self.current_notebook).text_size)
            .clamp(*range.start(), *range.end());
        let setting_change = match change {
            TextSizeChange::Larger => Some(text_size + 1),
            TextSizeChange::Smaller => Some(text_size - 1),
            TextSizeChange::Default => None,
        }
        .map_or(
            Some(SettingChange::Clear {
                holder,
                setting: &TEXT_SIZE,
            }),
            |stepped| {
                range.contains(&stepped).then_some(SettingChange::Set {
                    holder,
                    setting: &TEXT_SIZE,
                    value: SettingValue::Number(stepped),
                    settled: true,
                })
            },
        );
        if let Some(setting_change) = setting_change {
            self.selection = self
                .selection
                .map(|selection| SelectionWithCaretGoal::new(selection.selection()));
            applying.change_setting(setting_change);
        }
        true
    }
}
