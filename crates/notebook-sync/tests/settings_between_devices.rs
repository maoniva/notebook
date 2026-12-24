use std::path::{Path, PathBuf};

use notebook_model::{
    SettingValue, SettingWrites, SettingsHolder, SyncedSettingRow, SyncedSettings,
};
use notebook_store::{Content, ContentId, Save};
use notebook_sync::payload;
use notebook_test_support::make_library_file;
use notebook_test_support::sync_harness::{HarnessServer, sync_library_file};

use sync_protocol::{ErrorReply, PullRequest, ServerFailure, Timestamp};

use crate::another_device::{delete_from_the_server, save_as_another_device, signed_in_with_key};
use crate::notes::{library_of_notes, note_block, notebook_id};
use crate::opened_library::{opened, queued_records, rows_of, stored_cursor};
use crate::support::{NINETY_ONE_DAYS_AFTER_THE_HARNESS_START, font_of, row_of};
use crate::two_devices::{TwoDevices, save_to};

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

fn empty_library_of_c(devices: &TwoDevices) -> PathBuf {
    let c_library = devices.a_library.with_file_name("c.sqlite");
    make_library_file(Save::default(), &c_library).expect("C's library");
    c_library
}

fn settings_a_device_that_joins_is_given(
    devices: &TwoDevices,
    server: &mut HarnessServer,
) -> SyncedSettings {
    let c_library = empty_library_of_c(devices);
    let mut c_keys = devices.a_keys.another_device();
    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C joins");
    rows_of(&c_library).settings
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
    let c_library = empty_library_of_c(&devices);
    let weight = row_of(library, "font_weight", "ios", SettingValue::Number(300), 1);
    save_rows(&c_library, &[font_of(library, "system", 1), weight.clone()]);
    let mut c_keys = devices.a_keys.another_device();

    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C joins");
    devices.a_syncs(&mut server);

    let merged = settings_of(&[font_of(library, "eb_garamond", 2), weight]);
    assert_eq!(rows_of(&c_library).settings, merged);
    assert_eq!(rows_of(&devices.a_library).settings, merged);
}

#[test]
fn the_librarys_settings_a_pull_from_the_start_finds_missing_stay_and_are_pushed_anew() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/settings-missing-from-the-server",
        library_of_notes(&[1]),
    );
    let font = font_of(SettingsHolder::Library, "eb_garamond", 1);
    save_rows(&devices.b_library, std::slice::from_ref(&font));
    devices.b_syncs(&mut server);
    let (signed, _key) =
        signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);
    delete_from_the_server(server.contract(), signed, ContentId::LibrarySettings);
    server
        .contract()
        .set_clock(Timestamp::new(NINETY_ONE_DAYS_AFTER_THE_HARNESS_START).expect("a timestamp"));
    let c_library = empty_library_of_c(&devices);
    let mut c_keys = devices.a_keys.another_device();
    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C joins");
    assert_eq!(rows_of(&c_library).settings, SyncedSettings::default());
    let an_edit_whose_push_forgets_the_deletion = Save {
        blocks: vec![note_block(0, 0, "Edited on C")],
        ..Save::default()
    };
    save_to(&c_library, an_edit_whose_push_forgets_the_deletion);
    let (signed, _key) = signed_in_with_key(&c_library, &mut c_keys, &mut server, 3);
    let cursor_of_b = {
        let (_storage, part_work) = opened(&devices.b_library);
        stored_cursor(&part_work).expect("B holds a cursor")
    };
    let pull_of_b = PullRequest {
        cursor: cursor_of_b,
    };
    assert_eq!(
        server.contract().pull(signed, &pull_of_b),
        Err(ServerFailure::Refused(ErrorReply::CursorExpired))
    );

    devices.b_syncs(&mut server);

    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C syncs");
    let held = settings_of(&[font]);
    assert_eq!(rows_of(&devices.b_library).settings, held);
    assert_eq!(rows_of(&c_library).settings, held);
}

#[test]
fn a_newer_value_the_server_lost_is_sent_again_by_a_device_that_changed_nothing() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/settings-older-on-the-server",
        library_of_notes(&[1]),
    );
    let library = SettingsHolder::Library;
    let newer = font_of(library, "eb_garamond", 2_000);
    save_rows(&devices.a_library, std::slice::from_ref(&newer));
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    let (signed, key) = signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);
    let older = payload(&Content::LibrarySettings(settings_of(&[font_of(
        library, "system", 1_000,
    )])));
    save_as_another_device(
        server.contract(),
        signed,
        &key,
        ContentId::LibrarySettings,
        &older,
    );

    devices.b_syncs(&mut server);

    let held = settings_of(&[newer]);
    assert_eq!(rows_of(&devices.b_library).settings, held);
    assert_eq!(
        settings_a_device_that_joins_is_given(&devices, &mut server),
        held
    );
}
