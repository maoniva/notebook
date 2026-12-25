use std::path::Path;

use notebook_model::{
    Block, DeviceSettingRow, Kind, NoteOrder, SettingValue, SettingWrites, SettingsHolder,
    StoredSettings, SyncedEntry, SyncedSettingRow, Time,
};
use notebook_store::{
    ChangeNumber, ContentId, NotePart, NoteRequest, Save, SearchRequest, StorageAnswer,
    StorageRequest, StoreError,
};
use rusqlite::Connection;

use crate::library_file::{
    NOTEBOOK_RUST_APPLICATION_ID, header_numbers, open, schema_text, sqlite_file,
};
use crate::saved_heights::saved_heights;
use crate::support::{
    Asker, ScratchLibrary, block_id, new_library, note_blocks, note_id, notebook_id,
    notebook_to_put, read_settings,
};

const VERSION_4: &[u8] = include_bytes!("library-files/version-4.sqlite");
const VERSION_5: &[u8] = include_bytes!("library-files/version-5.sqlite");
const VERSION_6: &[u8] = include_bytes!("library-files/version-6.sqlite");
const VERSION_7: &[u8] = include_bytes!("library-files/version-7.sqlite");
const VERSION_8: &[u8] = include_bytes!("library-files/version-8.sqlite");
const VERSION_9: &[u8] = include_bytes!("library-files/version-9.sqlite");
const VERSION_10: &[u8] = include_bytes!("library-files/version-10.sqlite");
const VERSION_11: &[u8] = include_bytes!("library-files/version-11.sqlite");
const VERSION_12: &[u8] = include_bytes!("library-files/version-12.sqlite");
const VERSION_13: &[u8] = include_bytes!("library-files/version-13.sqlite");
const VERSION_14: &[u8] = include_bytes!("library-files/version-14.sqlite");
const VERSION_15: &[u8] = include_bytes!("library-files/version-15.sqlite");
const VERSION_16: &[u8] = include_bytes!("library-files/version-16.sqlite");
const VERSION_15_WITH_A_SAVED_TEXT_SIZE: &[u8] =
    include_bytes!("library-files/version-15-with-a-saved-text-size.sqlite");

fn library_from(saved: &[u8]) -> ScratchLibrary {
    let path = new_library();
    std::fs::write(&path, saved).expect("the saved file is copied");
    path
}

fn note_texts(asker: &mut Asker, note: u32) -> Vec<String> {
    let request = NoteRequest {
        note: note_id(note),
        part: NotePart::Whole,
    };
    match asker.ask(StorageRequest::ReadNote(request)) {
        Ok(StorageAnswer::Blocks(read)) => read
            .blocks
            .iter()
            .map(|note_block| note_block.block.text().to_owned())
            .collect(),
        other => panic!("the note's blocks are read, not {other:?}"),
    }
}

fn notes_found(asker: &mut Asker, text: &str) -> usize {
    let request = SearchRequest {
        text: text.to_owned(),
        notebook: notebook_id(),
        note_order: NoteOrder::Created,
    };
    match asker.ask(StorageRequest::Search(request)) {
        Ok(StorageAnswer::SearchHits(hits)) => hits.len(),
        other => panic!("the search answers with hits, not {other:?}"),
    }
}

fn new_library_schema() -> String {
    let path = new_library();
    Asker::open(&path).close();
    schema_text(&path)
}

fn previews(path: &Path) -> Vec<Option<String>> {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare("SELECT preview FROM notes ORDER BY note_row")
        .expect("prepared");
    statement
        .query_map([], |row| row.get(0))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn foreign_key_problems(path: &Path) -> usize {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare("PRAGMA foreign_key_check")
        .expect("prepared");
    statement
        .query_map([], |_| Ok(()))
        .expect("checked")
        .count()
}

fn copy_beside(path: &Path, version: i64) -> std::path::PathBuf {
    path.with_file_name(format!("library-version-{version}.sqlite"))
}

#[test]
fn a_saved_file_of_each_version_opens_with_its_notes_and_the_tables_of_a_new_file() {
    for saved in [
        VERSION_4, VERSION_5, VERSION_6, VERSION_7, VERSION_8, VERSION_9, VERSION_10, VERSION_11,
        VERSION_12, VERSION_13, VERSION_14, VERSION_15, VERSION_16,
    ] {
        let path = library_from(saved);
        let mut asker = Asker::open(&path);
        assert_eq!(
            note_texts(&mut asker, 0),
            ["note 0 block 0", "note 0 block 1", "note 0 block 2"]
        );
        assert_eq!(
            note_texts(&mut asker, 1),
            ["note 1 block 0", "note 1 block 1", "note 1 block 2"]
        );
        assert_eq!(notes_found(&mut asker, "blo 2"), 2);
        asker.close();
        assert_eq!(header_numbers(&path), (NOTEBOOK_RUST_APPLICATION_ID, 17));
        assert_eq!(schema_text(&path), new_library_schema());
        assert_eq!(
            previews(&path),
            [
                Some("note 0 block 0".to_owned()),
                Some("note 1 block 0".to_owned())
            ]
        );
        assert_eq!(foreign_key_problems(&path), 0);
    }
}

fn notebook_names(path: &Path) -> Vec<String> {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare("SELECT name FROM notebooks ORDER BY notebook_row")
        .expect("prepared");
    statement
        .query_map([], |row| row.get(0))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn the_upgrade_from_version_9_numbers_the_later_of_two_notebooks_with_one_name_in_any_case() {
    let path = library_from(VERSION_9);
    Asker::open(&path).close();
    assert_eq!(notebook_names(&path), ["Journal", "journal 2"]);
}

#[test]
fn a_copy_of_the_file_before_its_upgrade_is_kept_beside_it() {
    let path = library_from(VERSION_4);
    Asker::open(&path).close();
    let copy = std::fs::read(copy_beside(&path, 4)).expect("the copy is beside the file");
    assert!(copy == VERSION_4, "the copy is the file before the upgrade");
    assert_eq!(header_numbers(&copy_beside(&path, 4)).1, 4);
}

#[test]
fn a_file_of_the_current_version_is_not_copied() {
    let path = new_library();
    Asker::open(&path).close();
    Asker::open(&path).close();
    let folder: Vec<_> = std::fs::read_dir(path.parent().expect("a folder"))
        .expect("the folder is read")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert_eq!(folder, ["library.sqlite"]);
}

#[test]
fn an_upgrade_that_fails_leaves_the_file_as_it_was_and_the_library_refused() {
    let path = library_from(VERSION_4);
    Connection::open(&path)
        .expect("the file opens")
        .execute_batch("CREATE TABLE saved_window_places (in_the_way INTEGER) STRICT;")
        .expect("a table is put in the way of the upgrade");
    let before = std::fs::read(&path).expect("the file is read");
    let mut asker = Asker::start();
    let Err(StoreError::Database(error)) = asker.ask(StorageRequest::Open(path.to_path_buf()))
    else {
        panic!("the upgrade fails");
    };
    assert!(
        error
            .to_string()
            .starts_with("table saved_window_places already exists"),
        "the upgrade fails on the table in its way, not with {error}"
    );
    assert_eq!(
        asker.ask(StorageRequest::ReadSettings),
        Err(StoreError::NotOpen)
    );
    asker.close();
    let after = std::fs::read(&path).expect("the file is read");
    assert!(after == before, "the file is as it was");
    assert_eq!(header_numbers(&path), (NOTEBOOK_RUST_APPLICATION_ID, 4));
}

#[test]
fn a_library_file_of_a_newer_version_is_refused_naming_both_versions() {
    let path = new_library();
    sqlite_file(&path, NOTEBOOK_RUST_APPLICATION_ID, 18);
    let refusal = open(&path);
    assert_eq!(refusal, Err(StoreError::NewerVersion { file_version: 18 }));
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "the library file is version 18, newer than version 17, the newest this app reads"
    );
}

#[test]
fn a_library_file_older_than_every_upgrade_is_refused_naming_both_versions() {
    let path = new_library();
    sqlite_file(&path, NOTEBOOK_RUST_APPLICATION_ID, 3);
    let refusal = open(&path);
    assert_eq!(
        refusal,
        Err(StoreError::TooOldToUpgrade { file_version: 3 })
    );
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "the library file is version 3, and this app upgrades only from version 4"
    );
}

#[test]
fn the_upgrade_from_version_12_queues_nothing_and_a_later_save_queues_what_it_changes() {
    let path = library_from(VERSION_12);
    let mut asker = Asker::open(&path);
    let read_queue = |asker: &Asker| {
        asker
            .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 100))
            .expect("the change queue is read")
            .into_iter()
            .map(|change| (change.id, change.change_number.0))
            .collect::<Vec<_>>()
    };
    assert_eq!(read_queue(&asker), []);
    let mut renamed = notebook_to_put();
    renamed.name = "Diary".to_owned();
    let save = Save {
        notebooks: vec![renamed],
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(
        read_queue(&asker),
        [(ContentId::Notebook(notebook_id()), 1)]
    );
    asker.close();
}

#[test]
fn the_upgrade_from_version_13_keeps_the_saved_heights_and_a_changed_block_still_forgets_them() {
    let path = library_from(VERSION_13);
    let mut asker = Asker::open(&path);
    assert_eq!(
        saved_heights(&mut asker),
        (vec![Some(44), Some(66)], Some(22))
    );
    let changed = Save {
        blocks: note_blocks(1, &["changed"], 3),
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(changed))),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(saved_heights(&mut asker), (vec![Some(44), None], None));
    asker.close();
}

#[derive(Debug, PartialEq, Eq)]
struct StoredBlock {
    block_row: i64,
    id: Vec<u8>,
    note_row: i64,
    order_key: Vec<u8>,
    kind: i64,
    checkbox_checked: i64,
    indent: i64,
    text: String,
    spans: Vec<u8>,
    sources: Vec<u8>,
    annotations: Vec<u8>,
}

fn block_rows(path: &Path) -> Vec<StoredBlock> {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare(
            "SELECT block_row, id, note_row, order_key, kind, checkbox_checked, indent, text, spans, \
             sources, annotations \
             FROM blocks ORDER BY block_row",
        )
        .expect("prepared");
    statement
        .query_map([], |row| {
            Ok(StoredBlock {
                block_row: row.get("block_row")?,
                id: row.get("id")?,
                note_row: row.get("note_row")?,
                order_key: row.get("order_key")?,
                kind: row.get("kind")?,
                checkbox_checked: row.get("checkbox_checked")?,
                indent: row.get("indent")?,
                text: row.get("text")?,
                spans: row.get("spans")?,
                sources: row.get("sources")?,
                annotations: row.get("annotations")?,
            })
        })
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn stored_body(number: u32, note_row: i64, order_key: u8, text: &str) -> StoredBlock {
    StoredBlock {
        block_row: i64::from(number) + 1,
        id: block_id(number).id().to_bytes().to_vec(),
        note_row,
        order_key: vec![order_key],
        kind: 0,
        checkbox_checked: 0,
        indent: 0,
        text: text.to_owned(),
        spans: vec![],
        sources: vec![],
        annotations: vec![],
    }
}

#[test]
fn the_upgrade_from_version_14_keeps_every_block_as_it_was() {
    let path = library_from(VERSION_14);
    let mut asker = Asker::open(&path);
    assert_eq!(
        saved_heights(&mut asker),
        (vec![Some(44), Some(66)], Some(22))
    );
    asker.close();
    assert_eq!(
        block_rows(&path),
        [
            StoredBlock {
                kind: 1,
                ..stored_body(0, 1, 0x80, "note 0 block 0")
            },
            StoredBlock {
                kind: 3,
                indent: 1,
                spans: vec![0, 0, 0, 0, 4, 0, 0, 0, 1],
                ..stored_body(1, 1, 0x81, "note 0 block 1")
            },
            StoredBlock {
                kind: 5,
                checkbox_checked: 1,
                indent: 8,
                ..stored_body(2, 1, 0x82, "note 0 block 2")
            },
            StoredBlock {
                kind: 2,
                ..stored_body(3, 2, 0x80, "note 1 block 0")
            },
            StoredBlock {
                kind: 4,
                indent: 2,
                ..stored_body(4, 2, 0x81, "note 1 block 1")
            },
            StoredBlock {
                kind: 5,
                ..stored_body(5, 2, 0x82, "note 1 block 2")
            },
        ]
    );
}

#[test]
fn a_library_upgraded_from_version_14_takes_a_dash_and_queues_only_its_block() {
    let path = library_from(VERSION_14);
    let mut asker = Asker::open(&path);
    let mut dash = note_blocks(1, &["a dash"], 3).remove(0);
    let mut parts = dash.block.into_parts();
    parts.kind = Kind::Dash;
    dash.block = Block::new(parts).expect("a block");
    let save = Save {
        blocks: vec![dash.clone()],
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    let request = NoteRequest {
        note: note_id(1),
        part: NotePart::Whole,
    };
    let Ok(StorageAnswer::Blocks(read)) = asker.ask(StorageRequest::ReadNote(request)) else {
        panic!("the note's blocks are read");
    };
    assert_eq!(read.blocks[0], dash);
    let queued: Vec<_> = asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(9), 100))
        .expect("the change queue is read")
        .into_iter()
        .map(|change| change.id)
        .collect();
    assert_eq!(queued, [ContentId::Block(block_id(3))]);
    asker.close();
    assert_eq!(block_rows(&path)[3].kind, 6);
}

#[test]
fn the_upgrade_from_version_15_keeps_a_saved_text_size_as_the_librarys_device_value() {
    let path = library_from(VERSION_15_WITH_A_SAVED_TEXT_SIZE);
    let mut asker = Asker::open(&path);
    assert_eq!(
        read_settings(&mut asker),
        StoredSettings {
            device: vec![DeviceSettingRow {
                holder: SettingsHolder::Library,
                setting: "text_size".to_owned(),
                value: SettingValue::Number(19),
            }],
            ..StoredSettings::default()
        }
    );
    assert_eq!(
        note_texts(&mut asker, 1),
        ["note 1 block 0", "note 1 block 1", "note 1 block 2"]
    );
}

#[test]
fn the_upgrade_from_version_15_without_a_saved_text_size_holds_no_settings() {
    let path = library_from(VERSION_15);
    let mut asker = Asker::open(&path);
    assert_eq!(read_settings(&mut asker), StoredSettings::default());
    assert_eq!(
        note_texts(&mut asker, 0),
        ["note 0 block 0", "note 0 block 1", "note 0 block 2"]
    );
}

fn queued_kinds_and_numbers(path: &Path) -> Vec<(i64, i64)> {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare("SELECT content_kind, change_number FROM unsynced_changes ORDER BY change_number")
        .expect("prepared");
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("read")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn a_library_upgraded_from_version_15_keeps_its_queue_and_queues_the_librarys_settings_after_it() {
    let path = library_from(VERSION_15);
    let queued_before = queued_kinds_and_numbers(&path);
    let mut asker = Asker::open(&path);
    let save = Save {
        settings: SettingWrites {
            synced: vec![SyncedSettingRow {
                holder: SettingsHolder::Library,
                entry: SyncedEntry {
                    setting: "font".to_owned(),
                    platform: String::new(),
                    value: None,
                    changed: Time::from_unix_millis(5),
                },
            }],
            ..SettingWrites::default()
        },
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    asker.close();
    assert_eq!(
        queued_before,
        [
            (0, 1),
            (1, 2),
            (1, 3),
            (2, 4),
            (2, 5),
            (2, 6),
            (2, 7),
            (2, 8),
            (2, 9)
        ]
    );
    assert_eq!(
        queued_kinds_and_numbers(&path),
        [
            (0, 1),
            (1, 2),
            (1, 3),
            (2, 4),
            (2, 5),
            (2, 6),
            (2, 7),
            (2, 8),
            (2, 9),
            (3, 10)
        ]
    );
}

#[test]
fn the_upgrade_from_version_16_keeps_every_block_with_no_sources_or_annotations_and_queues_nothing()
{
    let path = library_from(VERSION_16);
    let mut asker = Asker::open(&path);
    assert_eq!(
        saved_heights(&mut asker),
        (vec![Some(44), Some(66)], Some(22))
    );
    asker.close();
    assert_eq!(
        block_rows(&path),
        [
            StoredBlock {
                kind: 1,
                ..stored_body(0, 1, 0x80, "note 0 block 0")
            },
            StoredBlock {
                kind: 3,
                indent: 1,
                spans: vec![0, 0, 0, 0, 4, 0, 0, 0, 1],
                ..stored_body(1, 1, 0x81, "note 0 block 1")
            },
            StoredBlock {
                kind: 5,
                checkbox_checked: 1,
                indent: 8,
                ..stored_body(2, 1, 0x82, "note 0 block 2")
            },
            StoredBlock {
                kind: 2,
                ..stored_body(3, 2, 0x80, "note 1 block 0")
            },
            StoredBlock {
                kind: 4,
                indent: 2,
                ..stored_body(4, 2, 0x81, "note 1 block 1")
            },
            StoredBlock {
                kind: 6,
                indent: 3,
                ..stored_body(5, 2, 0x82, "note 1 block 2")
            },
        ]
    );
    assert_eq!(
        queued_kinds_and_numbers(&path),
        [
            (0, 1),
            (1, 2),
            (1, 3),
            (2, 4),
            (2, 5),
            (2, 6),
            (2, 7),
            (2, 8),
            (2, 9)
        ]
    );
}
