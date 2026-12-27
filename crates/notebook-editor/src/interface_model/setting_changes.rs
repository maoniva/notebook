use notebook_model::SettingValue;
use notebook_settings::{
    CAPITALIZE_SENTENCES, CHECK_SPELLING, CORRECT_SPELLING, SettingChange, SettingsHolder,
    TEXT_SIZE,
};

use super::applying::Applying;
use super::{Action, InterfaceModel, LoadedNotebook};
use crate::actions::{NamedAction, TextSizeChange};
use crate::caret_movement::SelectionWithCaretGoal;

/// Gives back the change to the settings `action` names, as `SetSetting` and `ResetAppearance` do, and says whether it
/// named one.
pub fn give_setting_change(
    action: Action,
    applying: &mut Applying<'_, impl LoadedNotebook>,
) -> bool {
    let change = match action {
        Action::SetSetting {
            setting,
            value,
            settled,
        } => SettingChange::Set {
            holder: SettingsHolder::Library,
            setting,
            value,
            settled,
        },
        Action::ResetAppearance => SettingChange::ResetAppearance,
        _ => return false,
    };
    applying.change_setting(change);
    true
}

/// Puts on `applying` the change that turns `setting`, whose value is 1 or 0, on where it is off and off where it is on,
/// as the library's own value, or no change while no settings are held. Says that the action was taken, as it always is.
pub fn toggle_typing_switch(
    action: NamedAction,
    applying: &mut Applying<'_, impl LoadedNotebook>,
) -> bool {
    let setting = match action {
        NamedAction::ToggleCheckSpelling => &CHECK_SPELLING,
        NamedAction::ToggleCorrectSpelling => &CORRECT_SPELLING,
        NamedAction::ToggleCapitalizeSentences => &CAPITALIZE_SENTENCES,
        _ => return false,
    };
    if let Some(settings) = applying.settings() {
        let is_on = settings.setting_is_on(setting);
        applying.change_setting(SettingChange::Set {
            holder: SettingsHolder::Library,
            setting,
            value: SettingValue::Number(i64::from(!is_on)),
            settled: true,
        });
    }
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
        let setting_change = match change {
            TextSizeChange::Larger | TextSizeChange::Smaller => {
                let text_size = settings.in_effect_in(self.current_notebook).text_size;
                stepped_text_size(text_size, change).map(|stepped| SettingChange::Set {
                    holder,
                    setting: &TEXT_SIZE,
                    value: SettingValue::Number(stepped),
                    settled: true,
                })
            }
            TextSizeChange::Default => {
                settings
                    .holds_value(holder, &TEXT_SIZE)
                    .then_some(SettingChange::Clear {
                        holder,
                        setting: &TEXT_SIZE,
                    })
            }
        };
        if let Some(setting_change) = setting_change {
            self.selection = self
                .selection
                .map(|selection| SelectionWithCaretGoal::new(selection.selection()));
            applying.change_setting(setting_change);
        }
        true
    }
}

fn stepped_text_size(text_size: u16, change: TextSizeChange) -> Option<i64> {
    let range = TEXT_SIZE.number_range()?;
    let text_size = i64::from(text_size).clamp(*range.start(), *range.end());
    let stepped = if change == TextSizeChange::Larger {
        text_size + 1
    } else {
        text_size - 1
    };
    range.contains(&stepped).then_some(stepped)
}
