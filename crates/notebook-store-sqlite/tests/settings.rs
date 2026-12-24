use notebook_model::{
    DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NotebookId, SettingValue,
    SettingWrites, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettingRow, SyncedSettings,
    Time,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, Save, StorageAnswer, StorageRequest, SyncedNotebook,
};

use crate::support::{
    Asker, CREATED, fixed_id, new_library, notebook_id, notebook_save, notebook_to_put,
    read_settings,
};

pub fn save_settings(asker: &mut Asker, settings: SettingWrites) {
    let save = Save {
        settings,
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

pub fn synced(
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

pub fn device(holder: SettingsHolder, setting: &str, value: SettingValue) -> DeviceSettingRow {
    DeviceSettingRow {
        holder,
        setting: setting.to_owned(),
        value,
    }
}

pub fn synced_writes(rows: Vec<SyncedSettingRow>) -> SettingWrites {
    SettingWrites {
        synced: rows,
        ..SettingWrites::default()
    }
}

pub fn queued(asker: &Asker) -> Vec<(ContentId, i64)> {
    asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 100))
        .expect("the change queue is read")
        .into_iter()
        .map(|change| (change.id, change.change_number.0))
        .collect()
}

pub fn library_with_a_notebook() -> (crate::support::ScratchLibrary, Asker) {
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
    let (_path, mut asker) = library_with_a_notebook();
    let before = queued(&asker);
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
    assert_eq!(before, [(ContentId::Notebook(notebook_id()), 1)]);
    assert_eq!(
        queued(&asker),
        [
            (ContentId::Notebook(notebook_id()), 3),
            (ContentId::LibrarySettings, 4),
        ]
    );
}

#[test]
fn a_synced_value_put_again_unchanged_queues_nothing() {
    let (_path, mut asker) = library_with_a_notebook();
    let row = synced(SettingsHolder::Library, "line_height", "", Some(12_500), 1);
    save_settings(&mut asker, synced_writes(vec![row.clone()]));
    let before = queued(&asker);
    save_settings(&mut asker, synced_writes(vec![row]));
    assert_eq!(queued(&asker), before);
}

#[test]
fn a_device_value_and_a_kept_setting_queue_nothing() {
    let (_path, mut asker) = library_with_a_notebook();
    let before = queued(&asker);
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
    assert_eq!(queued(&asker), before);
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
fn the_change_queue_gives_each_holder_with_every_synced_value_it_holds_and_no_device_value() {
    let (_path, mut asker) = library_with_a_notebook();
    let notebook = SettingsHolder::Notebook(notebook_id());
    let of_the_library = [
        synced(SettingsHolder::Library, "a_later_setting", "", Some(3), 1),
        synced(SettingsHolder::Library, "font_weight", "ios", None, 2),
    ];
    let of_the_notebook = synced(notebook, "text_size", "", Some(24), 3);
    save_settings(
        &mut asker,
        SettingWrites {
            synced: [&of_the_library[..], std::slice::from_ref(&of_the_notebook)].concat(),
            device: vec![DeviceSettingWrite::Put(device(
                SettingsHolder::Library,
                "text_size",
                SettingValue::Number(19),
            ))],
            ..SettingWrites::default()
        },
    );

    let queued = asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 100))
        .expect("the change queue is read")
        .into_iter()
        .map(|change| change.content)
        .collect::<Vec<_>>();
    assert_eq!(
        queued,
        [
            Some(Content::LibrarySettings(SyncedSettings::from_entries(
                of_the_library.map(|row| row.entry).to_vec()
            ))),
            Some(Content::Notebook(SyncedNotebook {
                notebook: notebook_to_put(),
                settings: SyncedSettings::from_entries(vec![of_the_notebook.entry]),
            })),
        ]
    );
}

#[test]
fn queuing_everything_queues_the_librarys_settings_only_once_it_holds_a_synced_value() {
    let (_path, mut asker) = library_with_a_notebook();
    let queue_everything = |asker: &Asker| {
        asker
            .in_part_work(|transaction| {
                transaction.queue_everything()?;
                Ok(())
            })
            .expect("everything is queued");
        queued(asker)
    };
    assert_eq!(
        queue_everything(&asker),
        [(ContentId::Notebook(notebook_id()), 2)]
    );

    save_settings(
        &mut asker,
        synced_writes(vec![synced(SettingsHolder::Library, "font", "", None, 1)]),
    );
    assert_eq!(
        queue_everything(&asker),
        [
            (ContentId::Notebook(notebook_id()), 4),
            (ContentId::LibrarySettings, 5),
        ]
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(SettingsHolder::Library, "font", "", None, 2)]),
    );
    assert_eq!(
        queued(&asker),
        [
            (ContentId::Notebook(notebook_id()), 4),
            (ContentId::LibrarySettings, 6),
        ]
    );
}

#[test]
fn a_notebooks_synced_value_changed_again_queues_its_notebook_again() {
    let (_path, mut asker) = library_with_a_notebook();
    let notebook = SettingsHolder::Notebook(notebook_id());
    save_settings(
        &mut asker,
        synced_writes(vec![synced(notebook, "font", "", None, 1)]),
    );
    save_settings(
        &mut asker,
        synced_writes(vec![synced(notebook, "font", "", Some(2), 2)]),
    );
    assert_eq!(queued(&asker), [(ContentId::Notebook(notebook_id()), 3)]);
}
