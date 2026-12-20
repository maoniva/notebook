use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, SettingValue, SettingWrites, SettingsHolder,
    StoredSettings,
};
use notebook_settings::TEXT_SIZE;

use super::Saving;

impl Saving {
    /// Takes in the library's device value of the text size from the stored settings, when it holds a size.
    pub fn take_in_saved_text_size(&mut self, stored: &StoredSettings) {
        self.saved_text_size = library_text_size(stored);
    }
}

fn library_text_size(stored: &StoredSettings) -> Option<u32> {
    stored.device.iter().find_map(|row| {
        let SettingValue::Number(text_size) = row.value else {
            return None;
        };
        (row.holder == SettingsHolder::Library && row.setting == TEXT_SIZE.name())
            .then(|| {
                u32::try_from(text_size)
                    .ok()
                    .filter(|text_size| *text_size > 0)
            })
            .flatten()
    })
}

pub fn text_size_writes(text_size: u32) -> SettingWrites {
    SettingWrites {
        device: vec![DeviceSettingWrite::Put(DeviceSettingRow {
            holder: SettingsHolder::Library,
            setting: TEXT_SIZE.name().to_owned(),
            value: SettingValue::Number(i64::from(text_size)),
        })],
        ..SettingWrites::default()
    }
}
