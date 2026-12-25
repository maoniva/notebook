use std::path::Path;
use std::sync::mpsc;

use notebook_model::StoredSettings;
use notebook_store::{
    ChangeNumber, ContentId, PartWorkSender, RequestNumber, Save, Storage, StorageAnswer,
    StorageRequest,
};
use notebook_sync::{PartWorkAnswer, SyncPartWork, SyncPartWorkJob};
use notebook_test_support::LibraryRows;
use notebook_test_support::sync_harness::open_library_file;
use sync_protocol::Cursor;

pub fn opened(library_file: &Path) -> (Storage, PartWorkSender) {
    open_library_file(library_file).expect("the library file opens")
}

pub fn rows_of(library_file: &Path) -> LibraryRows {
    let (_storage, part_work) = opened(library_file);
    LibraryRows::read(&part_work).expect("the rows")
}

/// Saves `save` through `storage`, as the app does after an edit.
pub fn save(storage: &Storage, save: Save) {
    storage
        .send(RequestNumber(2), StorageRequest::Save(Box::new(save)))
        .expect("the storage thread runs");
    let saved = storage.wait_for_reply().map(|reply| reply.answer);
    assert!(matches!(saved, Some(Ok(StorageAnswer::Saved))), "{saved:?}");
}

/// The settings the library file holds.
pub fn stored_settings(library_file: &Path) -> StoredSettings {
    let (storage, _part_work) = opened(library_file);
    storage
        .send(RequestNumber(3), StorageRequest::ReadSettings)
        .expect("the storage thread runs");
    match storage.wait_for_reply().map(|reply| reply.answer) {
        Some(Ok(StorageAnswer::Settings(stored))) => stored,
        other => panic!("the settings are not read: {other:?}"),
    }
}

/// The records the change queue holds, oldest change first, of its first 64 rows.
pub fn queued_records(part_work: &PartWorkSender) -> Vec<ContentId> {
    let read = SyncPartWork::ReadChangeQueue {
        after: ChangeNumber(0),
        count: 64,
    };
    match run(part_work, read) {
        Ok(PartWorkAnswer::ChangeQueue(rows)) => {
            rows.into_iter().map(|row| row.change.id).collect()
        }
        other => panic!("the change queue is not read: {other:?}"),
    }
}

/// The cursor the library file holds.
pub fn stored_cursor(part_work: &PartWorkSender) -> Option<Cursor> {
    match run(part_work, SyncPartWork::ReadCursor) {
        Ok(PartWorkAnswer::Cursor(cursor)) => cursor,
        other => panic!("the cursor is not read: {other:?}"),
    }
}

fn run(
    part_work: &PartWorkSender,
    work: SyncPartWork,
) -> Result<PartWorkAnswer, notebook_store::StoreError> {
    let (answer, answered) = mpsc::channel();
    part_work
        .send(Box::new(SyncPartWorkJob::new(work, move |result| {
            let _taken = answer.send(result);
        })))
        .expect("the storage thread runs");
    answered.recv().expect("the part work is answered")
}
