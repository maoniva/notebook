use std::path::Path;
use std::sync::mpsc;

use notebook_store::{
    ChangeNumber, ContentId, PartWorkSender, RequestNumber, Save, Storage, StorageAnswer,
    StorageRequest,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{PartWorkAnswer, SYNC_FILE_PART, SyncPartWork, SyncPartWorkJob};
use notebook_test_support::{ScratchFolder, ScriptFailure};

/// A new, empty folder under the worktree's scratch folder for one test's files, removed when the test passes.
pub fn new_test_folder() -> ScratchFolder {
    ScratchFolder::new("tests/notebook-test-support").expect("the test folder is made")
}

/// Removes the library a script that failed on purpose kept on disk.
pub fn remove_kept_library(failure: &ScriptFailure) {
    if let Some(folder) = failure
        .kept_library
        .as_ref()
        .and_then(|library| library.parent())
    {
        std::fs::remove_dir_all(folder).expect("the kept library is removed");
    }
}

/// The storage thread of the library file at `library_file`, opened, with the sync engine's file part.
pub fn opened(library_file: &Path) -> (Storage, PartWorkSender) {
    let (storage, part_work) =
        start_storage_thread_with_file_parts(vec![SYNC_FILE_PART]).expect("a storage thread");
    storage
        .send(
            RequestNumber(1),
            StorageRequest::Open(library_file.to_path_buf()),
        )
        .expect("the storage thread runs");
    let opened = storage.wait_for_reply().map(|reply| reply.answer);
    assert!(
        matches!(opened, Some(Ok(StorageAnswer::Opened))),
        "{opened:?}"
    );
    (storage, part_work)
}

/// Saves `save` through `storage`, as the app does after an edit.
pub fn save(storage: &Storage, save: Save) {
    storage
        .send(RequestNumber(2), StorageRequest::Save(Box::new(save)))
        .expect("the storage thread runs");
    let saved = storage.wait_for_reply().map(|reply| reply.answer);
    assert!(matches!(saved, Some(Ok(StorageAnswer::Saved))), "{saved:?}");
}

/// The records the change queue holds, oldest change first, of its first 64 rows.
pub fn queued_records(part_work: &PartWorkSender) -> Vec<ContentId> {
    let (answer, answered) = mpsc::channel();
    part_work
        .send(Box::new(SyncPartWorkJob::new(
            SyncPartWork::ReadChangeQueue {
                after: ChangeNumber(0),
                count: 64,
            },
            move |result| {
                let _taken = answer.send(result);
            },
        )))
        .expect("the storage thread runs");
    match answered.recv().expect("the part work is answered") {
        Ok(PartWorkAnswer::ChangeQueue(rows)) => {
            rows.into_iter().map(|row| row.change.id).collect()
        }
        other => panic!("the change queue is not read: {other:?}"),
    }
}
