use notebook_model::SettingValue;
use notebook_settings::{
    APPEARANCE_MODE, DeviceSettingWrite, FONT, FONT_WEIGHT, SettingChange, SettingWrites, Settings,
    SettingsHolder, TEXT_SIZE, TEXT_WIDTH,
};

use crate::support::{device, notebook, notebook_holder, number, settings_of, synced, text, time};

const fn set_text_width(holder: SettingsHolder, width: i64, settled: bool) -> SettingChange {
    SettingChange::Set {
        holder,
        setting: &TEXT_WIDTH,
        value: SettingValue::Number(width),
        settled,
    }
}

#[test]
fn a_settled_set_writes_a_synced_entry_changed_at_the_time_given() {
    let mut settings = settings_of(vec![], vec![], &[]);
    let writes = settings.change(set_text_width(notebook_holder(1), 700, true), time(1000));
    assert_eq!(
        writes,
        SettingWrites {
            synced: vec![synced(
                notebook_holder(1),
                "text_width",
                "",
                number(700),
                1000
            )],
            device: vec![],
            kept_on_device: vec![],
        }
    );
}

#[test]
fn a_settled_set_of_a_setting_of_each_platform_writes_under_this_devices_platform() {
    let mut settings = settings_of(vec![], vec![], &[]);
    let writes = settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &FONT_WEIGHT,
            value: SettingValue::Number(300),
            settled: true,
        },
        time(1000),
    );
    assert_eq!(
        writes.synced,
        [synced(
            SettingsHolder::Library,
            "font_weight",
            "macos",
            number(300),
            1000
        )]
    );
}

#[test]
fn a_settled_set_of_a_setting_of_this_device_writes_a_device_value() {
    let mut settings = settings_of(vec![], vec![], &[]);
    let writes = settings.change(
        SettingChange::Set {
            holder: SettingsHolder::Library,
            setting: &TEXT_SIZE,
            value: SettingValue::Number(16),
            settled: true,
        },
        time(1000),
    );
    assert_eq!(
        writes,
        SettingWrites {
            synced: vec![],
            device: vec![DeviceSettingWrite::Put(device(
                SettingsHolder::Library,
                "text_size",
                SettingValue::Number(16)
            ))],
            kept_on_device: vec![],
        }
    );
}

#[test]
fn a_change_is_never_earlier_than_one_millisecond_after_the_entry_it_replaces() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(600),
            5000,
        )],
        vec![],
        &[],
    );
    let writes = settings.change(
        set_text_width(SettingsHolder::Library, 700, true),
        time(1000),
    );
    assert_eq!(
        writes.synced,
        [synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(700),
            5001
        )]
    );
    let writes = settings.change(
        set_text_width(SettingsHolder::Library, 800, true),
        time(9000),
    );
    assert_eq!(
        writes.synced,
        [synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(800),
            9000
        )]
    );
}

#[test]
fn a_change_not_settled_writes_nothing_and_the_settled_one_after_it_writes_once() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(600),
            100,
        )],
        vec![],
        &[],
    );
    for (width, millis) in [(620, 200), (650, 300), (700, 400)] {
        let writes = settings.change(
            set_text_width(SettingsHolder::Library, width, false),
            time(millis),
        );
        assert_eq!(writes, SettingWrites::default());
    }
    let writes = settings.change(
        set_text_width(SettingsHolder::Library, 700, true),
        time(500),
    );
    assert_eq!(
        writes.synced,
        [synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(700),
            500
        )]
    );
}

#[test]
fn a_settled_change_equal_to_the_stored_value_writes_nothing_and_puts_it_back() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(600),
            100,
        )],
        vec![],
        &[],
    );
    settings.change(
        set_text_width(SettingsHolder::Library, 900, false),
        time(200),
    );
    let writes = settings.change(
        set_text_width(SettingsHolder::Library, 600, true),
        time(300),
    );
    assert_eq!(writes, SettingWrites::default());
    assert_eq!(settings.library_value(&TEXT_WIDTH), Some(number(600)));
}

#[test]
fn a_clear_of_a_synced_value_keeps_its_entry_with_no_value() {
    let mut settings = settings_of(
        vec![synced(notebook_holder(1), "font", "", text("system"), 100)],
        vec![],
        &[],
    );
    let writes = settings.change(
        SettingChange::Clear {
            holder: notebook_holder(1),
            setting: &FONT,
        },
        time(2000),
    );
    assert_eq!(
        writes.synced,
        [synced(notebook_holder(1), "font", "", None, 2000)]
    );
    let again = settings.change(
        SettingChange::Clear {
            holder: notebook_holder(1),
            setting: &FONT,
        },
        time(3000),
    );
    assert_eq!(again, SettingWrites::default());
}

#[test]
fn a_clear_of_a_device_value_removes_it() {
    let mut settings = settings_of(
        vec![],
        vec![device(
            SettingsHolder::Library,
            "text_size",
            SettingValue::Number(20),
        )],
        &[],
    );
    let writes = settings.change(
        SettingChange::Clear {
            holder: SettingsHolder::Library,
            setting: &TEXT_SIZE,
        },
        time(2000),
    );
    assert_eq!(
        writes.device,
        [DeviceSettingWrite::Remove {
            holder: SettingsHolder::Library,
            setting: "text_size".to_owned()
        }]
    );
}

#[test]
fn a_notebooks_value_of_a_setting_it_may_not_hold_is_never_written() {
    let mut settings = settings_of(vec![], vec![], &[]);
    let writes = settings.change(
        SettingChange::Set {
            holder: notebook_holder(1),
            setting: &APPEARANCE_MODE,
            value: SettingValue::Text("dark".to_owned()),
            settled: true,
        },
        time(1000),
    );
    assert_eq!(writes, SettingWrites::default());
}

fn settings_before_reset() -> Settings {
    settings_of(
        vec![
            synced(SettingsHolder::Library, "text_width", "", number(700), 100),
            synced(SettingsHolder::Library, "font", "", None, 100),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "macos",
                number(300),
                3000,
            ),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "ios",
                number(350),
                100,
            ),
            synced(
                SettingsHolder::Library,
                "unknown_setting",
                "",
                number(1),
                100,
            ),
            synced(notebook_holder(1), "text_width", "", number(900), 100),
        ],
        vec![
            device(
                SettingsHolder::Library,
                "text_size",
                SettingValue::Number(20),
            ),
            device(
                SettingsHolder::Library,
                "line_height",
                SettingValue::Number(20000),
            ),
            device(notebook_holder(1), "text_size", SettingValue::Number(22)),
        ],
        &["line_height"],
    )
}

#[test]
fn reset_appearance_clears_the_librarys_values_under_no_platform_this_platform_and_the_device() {
    let mut settings = settings_before_reset();
    let writes = settings.change(SettingChange::ResetAppearance, time(2000));
    assert_eq!(
        writes,
        SettingWrites {
            synced: vec![
                synced(SettingsHolder::Library, "font_weight", "macos", None, 3001),
                synced(SettingsHolder::Library, "text_width", "", None, 2000),
            ],
            device: vec![
                DeviceSettingWrite::Remove {
                    holder: SettingsHolder::Library,
                    setting: "line_height".to_owned()
                },
                DeviceSettingWrite::Remove {
                    holder: SettingsHolder::Library,
                    setting: "text_size".to_owned()
                },
            ],
            kept_on_device: vec![],
        }
    );
}

#[test]
fn reset_appearance_leaves_a_notebooks_values_and_the_flags() {
    let mut settings = settings_before_reset();
    settings.change(SettingChange::ResetAppearance, time(2000));
    let in_effect = settings.in_effect(notebook(1));
    assert_eq!(in_effect.text_width, 900);
    assert_eq!(in_effect.text_size, 22);
    assert_eq!(in_effect.line_height, 15294);
    let in_other_notebook = settings.in_effect(notebook(2));
    assert_eq!(in_other_notebook.text_width, 544);
    assert_eq!(in_other_notebook.font_weight, 400);
}

#[test]
fn a_clear_is_never_earlier_than_one_millisecond_after_the_entry_it_replaces() {
    let mut settings = settings_of(
        vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            number(600),
            5000,
        )],
        vec![],
        &[],
    );
    let writes = settings.change(
        SettingChange::Clear {
            holder: SettingsHolder::Library,
            setting: &TEXT_WIDTH,
        },
        time(1000),
    );
    assert_eq!(
        writes.synced,
        [synced(
            SettingsHolder::Library,
            "text_width",
            "",
            None,
            5001
        )]
    );
}

#[test]
fn reset_appearance_drops_the_librarys_changes_not_settled() {
    let mut settings = settings_of(vec![], vec![], &[]);
    settings.change(
        set_text_width(SettingsHolder::Library, 900, false),
        time(100),
    );
    settings.change(set_text_width(notebook_holder(1), 1000, false), time(100));
    let writes = settings.change(SettingChange::ResetAppearance, time(200));
    assert_eq!(writes, SettingWrites::default());
    assert_eq!(settings.library_value(&TEXT_WIDTH), None);
    assert_eq!(settings.in_effect(notebook(2)).text_width, 544);
    assert_eq!(settings.in_effect(notebook(1)).text_width, 1000);
}
