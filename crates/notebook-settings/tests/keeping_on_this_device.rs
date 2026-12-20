use notebook_model::{SettingValue, SyncedSettings};
use notebook_settings::{
    DeviceSettingWrite, KeptOnDeviceWrite, SettingChange, SettingWrites, SettingsHolder, TEXT_WIDTH,
};

use crate::support::{device, notebook, notebook_holder, number, settings_of, synced, time};

const fn keep_text_width(kept: bool) -> SettingChange {
    SettingChange::KeepOnThisDevice {
        setting: &TEXT_WIDTH,
        kept,
    }
}

#[test]
fn keeping_a_setting_copies_its_values_into_device_values_and_leaves_them_unchanged() {
    let mut settings = settings_of(
        vec![
            synced(SettingsHolder::Library, "text_width", "", number(700), 100),
            synced(notebook_holder(1), "text_width", "", number(900), 100),
            synced(notebook_holder(2), "text_width", "", None, 100),
        ],
        vec![],
        &[],
    );
    let writes = settings.change(keep_text_width(true), time(1000));
    assert_eq!(
        writes,
        SettingWrites {
            synced: vec![],
            device: vec![
                DeviceSettingWrite::Put(device(
                    SettingsHolder::Library,
                    "text_width",
                    SettingValue::Number(700)
                )),
                DeviceSettingWrite::Put(device(
                    notebook_holder(1),
                    "text_width",
                    SettingValue::Number(900)
                )),
            ],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "text_width".to_owned(),
                kept: true
            }],
        }
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 900);
    assert_eq!(settings.in_effect(notebook(2)).text_width, 700);
}

#[test]
fn a_synced_value_arriving_while_kept_is_read_by_nothing() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(700),
            100,
        )],
        vec![device(
            SettingsHolder::Library,
            "text_width",
            SettingValue::Number(700),
        )],
        &["text_width"],
    );
    settings.take_remote(
        SettingsHolder::Library,
        SyncedSettings::from_entries(vec![
            synced(
                SettingsHolder::Library,
                "text_width",
                "",
                number(1100),
                5000,
            )
            .entry,
        ]),
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 700);
}

#[test]
fn a_change_to_a_kept_setting_writes_a_device_value() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(700),
            100,
        )],
        vec![device(
            SettingsHolder::Library,
            "text_width",
            SettingValue::Number(700),
        )],
        &["text_width"],
    );
    let writes = settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &TEXT_WIDTH,
            value: SettingValue::Number(650),
            settled: true,
        },
        time(1000),
    );
    assert_eq!(
        writes.device,
        [DeviceSettingWrite::Put(device(
            SettingsHolder::Library,
            "text_width",
            SettingValue::Number(650)
        ))]
    );
    assert_eq!(writes.synced, []);
}

#[test]
fn lifting_the_flag_removes_the_device_values_and_gives_the_synced_value() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(1100),
            5000,
        )],
        vec![
            device(
                SettingsHolder::Library,
                "text_width",
                SettingValue::Number(700),
            ),
            device(notebook_holder(1), "text_width", SettingValue::Number(900)),
        ],
        &["text_width"],
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 900);
    let writes = settings.change(keep_text_width(false), time(6000));
    assert_eq!(
        writes,
        SettingWrites {
            synced: vec![],
            device: vec![
                DeviceSettingWrite::Remove {
                    holder: SettingsHolder::Library,
                    setting: "text_width".to_owned()
                },
                DeviceSettingWrite::Remove {
                    holder: notebook_holder(1),
                    setting: "text_width".to_owned()
                },
            ],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "text_width".to_owned(),
                kept: false
            }],
        }
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 1100);
}

#[test]
fn keeping_a_setting_already_kept_writes_nothing() {
    let mut settings = settings_of(vec![], vec![], &["text_width"]);
    assert_eq!(
        settings.change(keep_text_width(true), time(1000)),
        SettingWrites::default()
    );
    let mut settings = settings_of(vec![], vec![], &[]);
    assert_eq!(
        settings.change(keep_text_width(false), time(1000)),
        SettingWrites::default()
    );
}

#[test]
fn a_setting_of_the_reach_this_device_is_never_kept() {
    let mut settings = settings_of(vec![], vec![], &[]);
    let writes = settings.change(
        SettingChange::KeepOnThisDevice {
            setting: &notebook_settings::TEXT_SIZE,
            kept: true,
        },
        time(1000),
    );
    assert_eq!(writes, SettingWrites::default());
}

#[test]
fn keeping_a_setting_removes_a_leftover_device_value_of_a_holder_with_no_synced_value() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(700),
            100,
        )],
        vec![device(
            notebook_holder(1),
            "text_width",
            SettingValue::Number(1000),
        )],
        &[],
    );
    let writes = settings.change(keep_text_width(true), time(1000));
    assert_eq!(
        writes.device,
        [
            DeviceSettingWrite::Put(device(
                SettingsHolder::Library,
                "text_width",
                SettingValue::Number(700)
            )),
            DeviceSettingWrite::Remove {
                holder: notebook_holder(1),
                setting: "text_width".to_owned()
            },
        ]
    );
    assert_eq!(settings.in_effect(notebook(1)).text_width, 700);
}
