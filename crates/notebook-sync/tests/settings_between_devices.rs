use std::path::Path;

use notebook_model::{
    SettingValue, SettingWrites, SettingsHolder, SyncedEntry, SyncedSettingRow, SyncedSettings,
    Time,
};
use notebook_store::Save;
use notebook_test_support::make_library_file;
use notebook_test_support::sync_harness::{HarnessServer, sync_library_file};

use crate::notes::{library_of_notes, notebook_id};
use crate::opened_library::{opened, queued_records, rows_of};
use crate::two_devices::{TwoDevices, save_to};

/// The font `font` set for `holder` on every device, `changed` milliseconds after 1970.
pub fn font_of(holder: SettingsHolder, font: &str, changed: i64) -> SyncedSettingRow {
    row_of(
        holder,
        "font",
        "",
        SettingValue::Text(font.to_owned()),
        changed,
    )
}

fn row_of(
    holder: SettingsHolder,
    setting: &str,
    platform: &str,
    value: SettingValue,
    changed: i64,
) -> SyncedSettingRow {
    SyncedSettingRow {
        holder,
        entry: SyncedEntry {
            setting: setting.to_owned(),
            platform: platform.to_owned(),
            value: Some(value),
            changed: Time::from_unix_millis(changed),
        },
    }
}

fn save_rows(library_file: &Path, rows: &[SyncedSettingRow]) {
    let settings = SettingWrites {
        synced: rows.to_vec(),
        ..SettingWrites::default()
    };
    save_to(
        library_file,
        Save {
            settings,
            ..Save::default()
        },
    );
}

fn settings_of(rows: &[SyncedSettingRow]) -> SyncedSettings {
    SyncedSettings::from_entries(rows.iter().map(|row| row.entry.clone()).collect())
}

fn assert_nothing_is_queued(devices: &TwoDevices) {
    for library_file in [&devices.a_library, &devices.b_library] {
        let (_storage, part_work) = opened(library_file);
        assert_eq!(queued_records(&part_work), []);
    }
}

#[test]
fn values_set_on_two_devices_are_all_held_by_both_with_a_setting_neither_knows() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/settings-on-two-devices",
        library_of_notes(&[1]),
    );
    let library = SettingsHolder::Library;
    let from_a = [
        font_of(library, "eb_garamond", 1),
        row_of(library, "a_later_setting", "", SettingValue::Number(-9), 1),
    ];
    let from_b = row_of(library, "font_weight", "ios", SettingValue::Number(300), 2);
    save_rows(&devices.a_library, &from_a);
    save_rows(&devices.b_library, std::slice::from_ref(&from_b));

    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    let [font, later_setting] = from_a;
    let every_value = settings_of(&[font, later_setting, from_b]);
    assert_eq!(rows_of(&devices.a_library).settings, every_value);
    assert_eq!(rows_of(&devices.b_library).settings, every_value);
    assert_nothing_is_queued(&devices);
}

fn later_font_after_syncs(folder: &str, holder: SettingsHolder, a_first: bool) -> TwoDevices {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(&mut server, folder, library_of_notes(&[1]));
    save_rows(&devices.a_library, &[font_of(holder, "eb_garamond", 2_000)]);
    save_rows(&devices.b_library, &[font_of(holder, "system", 1_000)]);
    if a_first {
        devices.a_syncs(&mut server);
    }
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    devices
}

#[test]
fn the_librarys_value_set_later_is_held_by_both_whichever_syncs_first() {
    let library = SettingsHolder::Library;
    for (folder, a_first) in [
        ("tests/settings-later-first", true),
        ("tests/settings-later-last", false),
    ] {
        let devices = later_font_after_syncs(folder, library, a_first);

        let later = settings_of(&[font_of(library, "eb_garamond", 2_000)]);
        assert_eq!(rows_of(&devices.a_library).settings, later);
        assert_eq!(rows_of(&devices.b_library).settings, later);
        assert_nothing_is_queued(&devices);
    }
}

#[test]
fn a_notebooks_value_set_later_is_held_by_both_whichever_syncs_first() {
    let notebook = SettingsHolder::Notebook(notebook_id());
    for (folder, a_first) in [
        ("tests/notebook-settings-later-first", true),
        ("tests/notebook-settings-later-last", false),
    ] {
        let devices = later_font_after_syncs(folder, notebook, a_first);

        let later = settings_of(&[font_of(notebook, "eb_garamond", 2_000)]);
        for library_file in [&devices.a_library, &devices.b_library] {
            let rows = rows_of(library_file);
            assert_eq!(rows.notebooks[0].settings, later);
            assert_eq!(rows.settings, SyncedSettings::default());
        }
        assert_nothing_is_queued(&devices);
    }
}

#[test]
fn a_device_that_joins_a_library_merges_the_settings_it_held() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/settings-of-a-device-that-joins",
        library_of_notes(&[1]),
    );
    let library = SettingsHolder::Library;
    save_rows(&devices.a_library, &[font_of(library, "eb_garamond", 2)]);
    devices.a_syncs(&mut server);
    let c_library = devices.a_library.with_file_name("c.sqlite");
    make_library_file(Save::default(), &c_library).expect("C's library");
    let weight = row_of(library, "font_weight", "ios", SettingValue::Number(300), 1);
    save_rows(&c_library, &[font_of(library, "system", 1), weight.clone()]);
    let mut c_keys = devices.a_keys.another_device();

    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C joins");
    devices.a_syncs(&mut server);

    let merged = settings_of(&[font_of(library, "eb_garamond", 2), weight]);
    assert_eq!(rows_of(&c_library).settings, merged);
    assert_eq!(rows_of(&devices.a_library).settings, merged);
}
