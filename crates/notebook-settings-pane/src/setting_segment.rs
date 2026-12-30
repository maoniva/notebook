use interface_kit::ControlSegment;
use notebook_model::SettingValue;
use notebook_settings::Setting;

use crate::settings_pane::SettingsPaneAction;

pub fn setting_segment<A: From<SettingsPaneAction>>(
    name: &'static str,
    words: &'static str,
    setting: &'static Setting,
    value: SettingValue,
) -> ControlSegment<A> {
    ControlSegment {
        name,
        words,
        action: SettingsPaneAction::Set {
            setting,
            value,
            settled: true,
        }
        .into(),
    }
}
