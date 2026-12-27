use notebook_model::{Id, NotebookId, SettingValue, SyncedEntry, Time};
use notebook_settings::{
    DeviceSettingRow, Settings, SettingsDeviceFacts, SettingsHolder, SettingsPlatform,
    StoredSettings, SyncedSettingRow,
};

pub const MAC: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("macos"),
    body_text_size: 13,
    replaces_misspelled_words: false,
    capitalizes_sentences: false,
};

pub const fn notebook(byte: u8) -> NotebookId {
    NotebookId::new(Id::from_bytes([byte; 16]))
}

pub const fn notebook_holder(byte: u8) -> SettingsHolder {
    SettingsHolder::Notebook(notebook(byte))
}

pub const fn number(value: i64) -> SettingValue {
    SettingValue::Number(value)
}

pub fn text(value: &str) -> SettingValue {
    SettingValue::Text(value.to_owned())
}

pub const fn time(millis: i64) -> Time {
    Time::from_unix_millis(millis)
}

pub fn synced(
    holder: SettingsHolder,
    name: &str,
    platform: &str,
    value: impl Into<Option<SettingValue>>,
    changed: i64,
) -> SyncedSettingRow {
    SyncedSettingRow {
        holder,
        entry: SyncedEntry {
            setting: name.to_owned(),
            platform: platform.to_owned(),
            value: value.into(),
            changed: time(changed),
        },
    }
}

pub fn device(holder: SettingsHolder, name: &str, value: SettingValue) -> DeviceSettingRow {
    DeviceSettingRow {
        holder,
        setting: name.to_owned(),
        value,
    }
}

pub fn settings_of(
    synced: Vec<SyncedSettingRow>,
    device: Vec<DeviceSettingRow>,
    kept_on_device: &[&str],
) -> Settings {
    Settings::from_stored(
        StoredSettings {
            synced,
            device,
            kept_on_device: kept_on_device.iter().map(|&name| name.to_owned()).collect(),
        },
        MAC,
    )
}
