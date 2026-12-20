use std::path::Path;

use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NotebookId, SettingValue,
    SettingWrites, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettingRow, Time,
};
use notebook_store::{ChangeNumber, ContentId, Save, StorageAnswer, StorageRequest};
use rusqlite::Connection;

use crate::support::{
    Asker, CREATED, fixed_id, new_library, notebook_id, notebook_save, read_settings,
};

const LIBRARY_SETTINGS_KIND: i64 = 3;
const NOTEBOOK_KIND: i64 = 0;

fn save_settings(asker: &mut Asker, settings: SettingWrites) {
    let save = Save {
        settings,
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn synced(
    holder: SettingsHolder,
    setting: &str,
    platform: &str,
    value: Option<i64>,
    changed: i64,
) -> SyncedSettingRow {
    SyncedSettingRow {
        holder,
        entry: SyncedEntry {
            setting: setting.to_owned(),
            platform: platform.to_owned(),
            value: value.map(SettingValue::Number),
            changed: Time::from_unix_millis(CREATED + changed),
        },
    }
}

fn device(holder: SettingsHolder, setting: &str, value: SettingValue) -> DeviceSettingRow {
    DeviceSettingRow {
        holder,
        setting: setting.to_owned(),
        value,
    }
}

fn synced_writes(rows: Vec<SyncedSettingRow>) -> SettingWrites {
    SettingWrites {
        synced: rows,
        ..SettingWrites::default()
    }
}

pub fn queue_rows_by_kind_id_and_number(path: &Path) -> Vec<(i64, Vec<u8>, i64)> {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare(
            "SELECT content_kind, id, change_number FROM unsynced_changes ORDER BY change_number",
        )
        .expect("prepared");
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn notebook_bytes(notebook: NotebookId) -> Vec<u8> {
    notebook.id().to_bytes().to_vec()
}

fn library_with_a_notebook() -> (crate::support::ScratchLibrary, Asker) {
    let path = new_library();
    let mut asker = Asker::open(&path);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(0, 0)))),
        Ok(StorageAnswer::Saved)
    );
    (path, asker)
}

#[test]
fn a_new_library_file_holds_no_settings() {
    let mut asker = Asker::open_new();
    assert_eq!(read_settings(&mut asker), StoredSettings::default());
}

#[test]
fn every_value_saved_reads_back_after_the_file_opens_again() {
    let (path, mut asker) = library_with_a_notebook();
    let notebook = SettingsHolder::Notebook(notebook_id());
    save_settings(
        &mut asker,
        SettingWrites {
            synced: vec![
                synced(SettingsHolder::Library, "line_height", "", Some(12_500), 1),
                synced(SettingsHolder::Library, "font_weight", "macos", None, 2),
                synced(notebook, "font", "", None, 3),
            ],
            device: vec![
                DeviceSettingWrite::Put(device(
                    SettingsHolder::Library,
                    "text_size",
                    SettingValue::Number(19),
                )),
                DeviceSettingWrite::Put(device(
                    notebook,
                    "font",
                    SettingValue::Text("serif".to_owned()),
                )),
            ],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "font".to_owned(),
                kept: true,
            }],
        },
    );
    asker.close();
    let mut asker = Asker::open(&path);
    assert_eq!(
        read_settings(&mut asker),
        StoredSettings {
            synced: vec![
                synced(SettingsHolder::Library, "font_weight", "macos", None, 2),
                synced(SettingsHolder::Library, "line_height", "", Some(12_500), 1),
                synced(notebook, "font", "", None, 3),
            ],
            device: vec![
                device(
                    SettingsHolder::Library,
                    "text_size",
                    SettingValue::Number(19)
                ),
                device(notebook, "font", SettingValue::Text("serif".to_owned())),
            ],
            kept_on_device: vec!["font".to_owned()],
        }
    );
}

#[test]
fn a_synced_value_put_again_replaces_the_one_of_its_holder_name_and_platform() {
    let mut asker = Asker::open_new();
    save_settings(
        &mut asker,
        synced_writes(vec![
            synced(SettingsHolder::Library, "text_width", "", Some(600), 1),
            synced(SettingsHolder::Library, "text_width", "ios", Some(400), 1),
        ]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(
            SettingsHolder::Library,
            "text_width",
            "",
            None,
            5,
        )]),
    );
    assert_eq!(
        read_settings(&mut asker).synced,
        [
            synced(SettingsHolder::Library, "text_width", "", None, 5),
            synced(SettingsHolder::Library, "text_width", "ios", Some(400), 1),
        ]
    );
}

#[test]
fn a_name_this_build_does_not_know_and_another_platforms_value_are_kept_through_a_save() {
    let mut asker = Asker::open_new();
    save_settings(
        &mut asker,
        synced_writes(vec![
            synced(SettingsHolder::Library, "a_later_setting", "", Some(3), 1),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "windows",
                Some(500),
                1,
            ),
        ]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(
            SettingsHolder::Library,
            "font_weight",
            "macos",
            Some(400),
            2,
        )]),
    );
    assert_eq!(
        read_settings(&mut asker).synced,
        [
            synced(SettingsHolder::Library, "a_later_setting", "", Some(3), 1),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "macos",
                Some(400),
                2
            ),
            synced(
                SettingsHolder::Library,
                "font_weight",
                "windows",
                Some(500),
                1
            ),
        ]
    );
}

#[test]
fn a_device_value_removed_and_a_setting_no_longer_kept_read_as_none() {
    let mut asker = Asker::open_new();
    save_settings(
        &mut asker,
        SettingWrites {
            device: vec![DeviceSettingWrite::Put(device(
                SettingsHolder::Library,
                "text_size",
                SettingValue::Number(19),
            ))],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "text_size".to_owned(),
                kept: true,
            }],
            ..SettingWrites::default()
        },
    );
    save_settings(
        &mut asker,
        SettingWrites {
            device: vec![DeviceSettingWrite::Remove {
                holder: SettingsHolder::Library,
                setting: "text_size".to_owned(),
            }],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "text_size".to_owned(),
                kept: false,
            }],
            ..SettingWrites::default()
        },
    );
    assert_eq!(read_settings(&mut asker), StoredSettings::default());
}

#[test]
fn a_synced_library_value_queues_the_librarys_settings_and_a_notebooks_queues_its_notebook() {
    let (path, mut asker) = library_with_a_notebook();
    let before = queue_rows_by_kind_id_and_number(&path);
    save_settings(
        &mut asker,
        synced_writes(vec![synced(
            SettingsHolder::Library,
            "line_height",
            "",
            Some(12_500),
            1,
        )]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(
            SettingsHolder::Notebook(notebook_id()),
            "font",
            "",
            None,
            2,
        )]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(
            SettingsHolder::Library,
            "line_height",
            "",
            Some(13_000),
            3,
        )]),
    );
    assert_eq!(before, [(NOTEBOOK_KIND, notebook_bytes(notebook_id()), 1)]);
    assert_eq!(
        queue_rows_by_kind_id_and_number(&path),
        [
            (NOTEBOOK_KIND, notebook_bytes(notebook_id()), 3),
            (LIBRARY_SETTINGS_KIND, vec![0; 16], 4),
        ]
    );
}

#[test]
fn a_synced_value_put_again_unchanged_queues_nothing() {
    let (path, mut asker) = library_with_a_notebook();
    let row = synced(SettingsHolder::Library, "line_height", "", Some(12_500), 1);
    save_settings(&mut asker, synced_writes(vec![row.clone()]));
    let before = queue_rows_by_kind_id_and_number(&path);
    save_settings(&mut asker, synced_writes(vec![row]));
    assert_eq!(queue_rows_by_kind_id_and_number(&path), before);
}

#[test]
fn a_device_value_and_a_kept_setting_queue_nothing() {
    let (path, mut asker) = library_with_a_notebook();
    let before = queue_rows_by_kind_id_and_number(&path);
    save_settings(
        &mut asker,
        SettingWrites {
            device: vec![
                DeviceSettingWrite::Put(device(
                    SettingsHolder::Library,
                    "text_size",
                    SettingValue::Number(19),
                )),
                DeviceSettingWrite::Put(device(
                    SettingsHolder::Notebook(notebook_id()),
                    "text_size",
                    SettingValue::Number(15),
                )),
            ],
            kept_on_device: vec![KeptOnDeviceWrite {
                setting: "text_size".to_owned(),
                kept: true,
            }],
            ..SettingWrites::default()
        },
    );
    assert_eq!(queue_rows_by_kind_id_and_number(&path), before);
}

#[test]
fn a_deleted_notebooks_values_go_with_it() {
    let (_path, mut asker) = library_with_a_notebook();
    let notebook = SettingsHolder::Notebook(notebook_id());
    save_settings(
        &mut asker,
        SettingWrites {
            synced: vec![
                synced(SettingsHolder::Library, "font", "", None, 1),
                synced(notebook, "font", "", None, 1),
            ],
            device: vec![DeviceSettingWrite::Put(device(
                notebook,
                "text_size",
                SettingValue::Number(15),
            ))],
            ..SettingWrites::default()
        },
    );
    let save = Save {
        notebooks_to_remove: vec![notebook_id()],
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(
        read_settings(&mut asker),
        StoredSettings {
            synced: vec![synced(SettingsHolder::Library, "font", "", None, 1)],
            ..StoredSettings::default()
        }
    );
}

#[test]
fn a_value_of_a_notebook_the_file_does_not_hold_is_not_written() {
    let mut asker = Asker::open_new();
    let absent = SettingsHolder::Notebook(NotebookId::new(fixed_id(1, 9)));
    save_settings(
        &mut asker,
        SettingWrites {
            synced: vec![synced(absent, "font", "", None, 1)],
            device: vec![DeviceSettingWrite::Put(device(
                absent,
                "text_size",
                SettingValue::Number(15),
            ))],
            ..SettingWrites::default()
        },
    );
    assert_eq!(read_settings(&mut asker), StoredSettings::default());
}

#[test]
fn reading_the_change_queue_passes_over_the_librarys_settings() {
    let (_path, mut asker) = library_with_a_notebook();
    save_settings(
        &mut asker,
        synced_writes(vec![synced(SettingsHolder::Library, "font", "", None, 1)]),
    );
    let read = asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 100))
        .expect("the change queue is read")
        .into_iter()
        .map(|change| (change.id, change.change_number.0))
        .collect::<Vec<_>>();
    assert_eq!(read, [(ContentId::Notebook(notebook_id()), 1)]);
}

#[test]
fn a_notebooks_synced_value_changed_again_queues_its_notebook_again() {
    let (path, mut asker) = library_with_a_notebook();
    let notebook = SettingsHolder::Notebook(notebook_id());
    save_settings(
        &mut asker,
        synced_writes(vec![synced(notebook, "font", "", None, 1)]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(notebook, "font", "", Some(2), 2)]),
    );
    assert_eq!(
        queue_rows_by_kind_id_and_number(&path),
        [(NOTEBOOK_KIND, notebook_bytes(notebook_id()), 3)]
    );
}
