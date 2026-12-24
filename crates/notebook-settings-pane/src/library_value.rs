use notebook_settings::SettingsInEffect;
use reactive_values::{Derived, Readable, ValueData, derived};

use crate::settings_pane::SettingsPaneProps;

pub fn library_value<T: Copy + PartialEq + ValueData + 'static>(
    props: SettingsPaneProps,
    name: &'static str,
    before_they_are_read: T,
    value: fn(&SettingsInEffect) -> T,
) -> Derived<T> {
    let settings = props.settings;
    derived(name, move || {
        settings.with(|settings| {
            settings
                .as_ref()
                .map_or(before_they_are_read, |settings| value(&settings.library))
        })
    })
}
