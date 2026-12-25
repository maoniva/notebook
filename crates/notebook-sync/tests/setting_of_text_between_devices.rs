use std::path::Path;

use notebook_model::{SettingValue, SettingsHolder, StoredSettings, Time};
use notebook_settings::{
    Reach, Setting, SettingChange, Settings, SettingsDeviceFacts, SettingsPlatform,
};
use notebook_store::{RequestNumber, Save, StorageAnswer, StorageRequest};
use notebook_test_support::sync_harness::HarnessServer;

use crate::notes::library_of_notes;
use crate::opened_library::opened;
use crate::two_devices::{TwoDevices, save_to};

const PROMPT: Setting =
    Setting::library_text_for_every_device("transcription_prompt", "Write what the page says.");

const MAC: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("macos"),
    body_text_size: 13,
};
const IPHONE: SettingsDeviceFacts = SettingsDeviceFacts {
    settings_platform: SettingsPlatform::new("ios"),
    body_text_size: 17,
};

fn stored_settings(library_file: &Path) -> StoredSettings {
    let (storage, _part_work) = opened(library_file);
    storage
        .send(RequestNumber(3), StorageRequest::ReadSettings)
        .expect("the storage thread runs");
    match storage.wait_for_reply().map(|reply| reply.answer) {
        Some(Ok(StorageAnswer::Settings(stored))) => stored,
        other => panic!("the settings are not read: {other:?}"),
    }
}

fn prompt_in_effect(library_file: &Path, device_facts: SettingsDeviceFacts) -> SettingValue {
    Settings::from_stored(stored_settings(library_file), device_facts)
        .value_in_effect(None, &PROMPT)
}

#[test]
fn a_new_setting_of_text_is_stored_synced_and_read_back_on_a_device_of_another_platform() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/setting-of-text",
        library_of_notes(&[1]),
    );
    assert_eq!(PROMPT.reach(), Reach::EveryDevice);
    assert_eq!(
        prompt_in_effect(&devices.b_library, IPHONE),
        SettingValue::Text("Write what the page says.".to_owned())
    );
    let typed = "Keep the line breaks.\n\n“Café” stays “Café”, and 日 stays 日.\n".to_owned();

    let mut settings_of_a = Settings::from_stored(stored_settings(&devices.a_library), MAC);
    let writes = settings_of_a.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &PROMPT,
            value: SettingValue::Text(typed.clone()),
            settled: true,
        },
        Time::from_unix_millis(1_000),
    );
    save_to(
        &devices.a_library,
        Save {
            settings: writes,
            ..Save::default()
        },
    );
    assert_eq!(
        prompt_in_effect(&devices.a_library, MAC),
        SettingValue::Text(typed.clone())
    );
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);

    assert_eq!(
        prompt_in_effect(&devices.b_library, IPHONE),
        SettingValue::Text(typed)
    );
}
