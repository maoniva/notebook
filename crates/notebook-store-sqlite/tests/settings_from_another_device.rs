use notebook_model::{SettingValue, SettingsHolder, StoredSettings, SyncedEntry, SyncedSettings};
use notebook_store::{
    ChangeNumber, Content, ContentId, NotebookToPut, RemoteChange, RemoteChangeWritten, RemoteItem,
    StorageAnswer, StorageRequest, StoredContent, SyncedNotebook,
};
use notebook_test_support::NoReceipt;

use crate::support::{
    Asker, library_with_a_notebook, notebook_id, notebook_to_put, queued, read_settings,
    save_settings, synced, synced_writes,
};

fn apply(asker: &mut Asker, item: RemoteItem) -> RemoteChangeWritten {
    let change = RemoteChange {
        items: vec![item],
        receipt: Box::new(NoReceipt),
    };
    match asker.ask(StorageRequest::ApplyRemoteChange(Box::new(change))) {
        Ok(StorageAnswer::RemoteChangeWritten(written)) => *written,
        other => panic!("expected a remote change written, but storage answered {other:?}"),
    }
}

fn library_entry(setting: &str, platform: &str, value: Option<i64>, changed: i64) -> SyncedEntry {
    synced(SettingsHolder::Library, setting, platform, value, changed).entry
}

fn library_settings(entries: &[SyncedEntry], read_change_number: Option<i64>) -> RemoteItem {
    RemoteItem::alone(
        ContentId::LibrarySettings,
        Some(Content::LibrarySettings(SyncedSettings::from_entries(
            entries.to_vec(),
        ))),
        read_change_number.map(ChangeNumber),
        false,
    )
}

#[test]
fn the_librarys_settings_of_another_device_are_stored_and_nothing_is_queued() {
    let (_path, mut asker) = library_with_a_notebook();
    let before = queued(&asker);
    let entries = [
        library_entry("a_later_setting", "", Some(3), 1),
        library_entry("font_weight", "macos", None, 2),
    ];

    let written = apply(&mut asker, library_settings(&entries, None));

    assert_eq!(written.refused, []);
    assert_eq!(written.written, [library_settings(&entries, None)]);
    assert_eq!(
        read_settings(&mut asker),
        StoredSettings {
            synced: vec![
                synced(SettingsHolder::Library, "a_later_setting", "", Some(3), 1),
                synced(SettingsHolder::Library, "font_weight", "macos", None, 2),
            ],
            ..StoredSettings::default()
        }
    );
    assert_eq!(queued(&asker), before);
}

#[test]
fn the_librarys_settings_merged_with_a_value_of_this_device_stay_queued() {
    let (_path, mut asker) = library_with_a_notebook();
    let mut item = library_settings(&[library_entry("line_height", "", Some(20_000), 1)], None);
    item.stays_queued = true;

    let written = apply(&mut asker, item);

    assert_eq!(written.refused, []);
    assert_eq!(
        queued(&asker).last(),
        Some(&(ContentId::LibrarySettings, 2))
    );
}

#[test]
fn the_librarys_settings_are_refused_once_a_value_was_saved_after_they_were_read() {
    let (_path, mut asker) = library_with_a_notebook();
    let saved_since = synced(SettingsHolder::Library, "line_height", "", Some(16_000), 5);
    save_settings(&mut asker, synced_writes(vec![saved_since.clone()]));

    let written = apply(
        &mut asker,
        library_settings(&[library_entry("line_height", "", Some(20_000), 1)], None),
    );

    assert_eq!(written.refused, [ContentId::LibrarySettings]);
    assert_eq!(read_settings(&mut asker).synced, [saved_since]);
}

#[test]
fn a_removal_of_the_librarys_settings_is_passed_over_and_its_values_stay() {
    let (_path, mut asker) = library_with_a_notebook();
    let held = synced(SettingsHolder::Library, "line_height", "", Some(16_000), 5);
    save_settings(&mut asker, synced_writes(vec![held.clone()]));

    let written = apply(
        &mut asker,
        RemoteItem::alone(
            ContentId::LibrarySettings,
            None,
            Some(ChangeNumber(2)),
            false,
        ),
    );

    assert_eq!(written.refused, []);
    assert_eq!(read_settings(&mut asker).synced, [held]);
}

#[test]
fn a_notebook_of_another_device_is_stored_with_its_settings_and_loses_none_it_held() {
    let (_path, mut asker) = library_with_a_notebook();
    let holder = SettingsHolder::Notebook(notebook_id());
    let held = synced(holder, "font_weight", "ios", Some(300), 1);
    save_settings(&mut asker, synced_writes(vec![held.clone()]));
    let arriving = synced(holder, "text_size", "", Some(24), 2);
    let renamed = NotebookToPut {
        name: "Renamed elsewhere".to_owned(),
        ..notebook_to_put()
    };

    let written = apply(
        &mut asker,
        RemoteItem::alone(
            ContentId::Notebook(notebook_id()),
            Some(Content::Notebook(SyncedNotebook {
                notebook: renamed.clone(),
                settings: SyncedSettings::from_entries(vec![arriving.entry.clone()]),
            })),
            Some(ChangeNumber(2)),
            false,
        ),
    );

    assert_eq!(written.refused, []);
    assert_eq!(
        asker.in_part_work(
            |transaction| transaction.read_content(ContentId::Notebook(notebook_id()))
        ),
        Ok(StoredContent {
            content: Some(Content::Notebook(SyncedNotebook {
                notebook: renamed,
                settings: SyncedSettings::from_entries(vec![held.entry, arriving.entry]),
            })),
            change_number: None,
        })
    );
}

#[test]
fn a_value_of_text_comes_back_as_text_from_the_librarys_settings() {
    let (_path, mut asker) = library_with_a_notebook();
    let entry = SyncedEntry {
        value: Some(SettingValue::Text("eb_garamond".to_owned())),
        ..library_entry("font", "", None, 1)
    };

    apply(
        &mut asker,
        library_settings(std::slice::from_ref(&entry), None),
    );

    assert_eq!(
        asker.in_part_work(|transaction| transaction.read_content(ContentId::LibrarySettings)),
        Ok(StoredContent {
            content: Some(Content::LibrarySettings(SyncedSettings::from_entries(
                vec![entry]
            ))),
            change_number: None,
        })
    );
}
