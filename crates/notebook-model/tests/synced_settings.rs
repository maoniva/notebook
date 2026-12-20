use notebook_model::{SettingValue, SyncedEntry, SyncedSettings, Time};

fn entry(name: &str, platform: &str, value: Option<SettingValue>, changed: i64) -> SyncedEntry {
    SyncedEntry {
        setting: name.to_owned(),
        platform: platform.to_owned(),
        value,
        changed: Time::from_unix_millis(changed),
    }
}

#[test]
fn entries_are_in_order_of_their_name_then_their_platform() {
    let settings = SyncedSettings::from_entries(vec![
        entry("font_weight", "macos", Some(SettingValue::Number(300)), 2),
        entry("font", "", Some(SettingValue::Text("inter".to_owned())), 1),
        entry("font_weight", "ios", None, 3),
    ]);
    assert_eq!(
        settings.entries(),
        [
            entry("font", "", Some(SettingValue::Text("inter".to_owned())), 1),
            entry("font_weight", "ios", None, 3),
            entry("font_weight", "macos", Some(SettingValue::Number(300)), 2),
        ]
    );
}

#[test]
fn a_put_entry_replaces_the_one_of_its_name_and_platform() {
    let mut settings = SyncedSettings::from_entries(vec![
        entry("text_width", "", Some(SettingValue::Number(600)), 5),
        entry("font", "", None, 4),
    ]);
    settings.put(entry("text_width", "", Some(SettingValue::Number(700)), 9));
    assert_eq!(
        settings.entries(),
        [
            entry("font", "", None, 4),
            entry("text_width", "", Some(SettingValue::Number(700)), 9),
        ]
    );
    assert_eq!(
        settings.entry("text_width", ""),
        Some(&entry("text_width", "", Some(SettingValue::Number(700)), 9))
    );
    assert_eq!(settings.entry("text_width", "macos"), None);
}

#[test]
fn of_two_entries_of_one_name_and_platform_the_last_given_is_kept() {
    let settings = SyncedSettings::from_entries(vec![
        entry("font", "", Some(SettingValue::Text("system".to_owned())), 7),
        entry("font", "", Some(SettingValue::Text("inter".to_owned())), 3),
    ]);
    assert_eq!(
        settings.entries(),
        [entry(
            "font",
            "",
            Some(SettingValue::Text("inter".to_owned())),
            3
        )]
    );
}
