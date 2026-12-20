use notebook_model::SettingValue;
use notebook_settings::{SettingChange, SettingsHolder, TEXT_SIZE};

use super::applying::Applying;
use super::{Action, InterfaceModel, LoadedNotebook};
use crate::actions::TextSizeChange;
use crate::caret_movement::SelectionWithCaretGoal;

pub fn give(action: Action, applying: &mut Applying<'_, impl LoadedNotebook>) -> bool {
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
    applying.change_setting(change)
}

impl InterfaceModel {
    pub(super) fn change_text_size(
        &mut self,
        change: TextSizeChange,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        self.selection = self
            .selection
            .map(|selection| SelectionWithCaretGoal::new(selection.selection()));
        let Some(settings) = applying.settings() else {
            return true;
        };
        let notebook_holder = self.current_notebook.map(SettingsHolder::Notebook);
        let holder = notebook_holder
            .filter(|&holder| settings.holds_value(holder, &TEXT_SIZE))
            .unwrap_or(SettingsHolder::Library);
        let in_effect = self.current_notebook.map_or_else(
            || settings.in_effect_in_library(),
            |notebook| settings.in_effect(notebook),
        );
        let text_size = i64::from(in_effect.text_size);
        let stepped = match change {
            TextSizeChange::Larger => text_size + 1,
            TextSizeChange::Smaller => text_size - 1,
            TextSizeChange::Default => {
                return applying.change_setting(SettingChange::Clear {
                    holder,
                    setting: &TEXT_SIZE,
                });
            }
        };
        if TEXT_SIZE
            .number_range()
            .is_some_and(|range| range.contains(&stepped))
        {
            applying.change_setting(SettingChange::Set {
                holder,
                setting: &TEXT_SIZE,
                value: SettingValue::Number(stepped),
                settled: true,
            });
        }
        true
    }
}
