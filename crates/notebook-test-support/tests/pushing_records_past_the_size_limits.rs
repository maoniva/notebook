use std::path::Path;
use std::sync::mpsc;

use host_test::TestKeyStore;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, NoteToPut, NotebookToPut, PartWorkSender, RequestNumber,
    Save, Storage, StorageAnswer, StorageRequest,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{PartWorkAnswer, SYNC_FILE_PART, SyncPartWork, SyncPartWorkJob, payload};
use notebook_sync_contract::{SyncStatus, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundDone, RoundEnd, sync_library_file,
};
use notebook_test_support::{LibraryRows, ScratchFolder, make_library_file};

const CREATED: i64 = 1_763_500_000_000;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn note_id() -> NoteId {
    NoteId::new(id([2, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn block_id(number: u8) -> BlockId {
    BlockId::new(id([3, number, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn note_block(number: u8, order_key: OrderKey, text: String) -> NoteBlock {
    NoteBlock {
        note: note_id(),
        block: Block::new(BlockParts {
            id: block_id(number),
            order_key,
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text,
            spans: Vec::new(),
        })
        .expect("a block"),
    }
}

/// A note of one notebook whose blocks hold `texts`, in order.
fn library_of_one_note(texts: Vec<String>) -> Save {
    let notebook = NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    let mut save = Save {
        notebooks: vec![NotebookToPut {
            id: notebook,
            name: "Large blocks".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: note_id(),
            notebook,
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        ..Save::default()
    };
    let mut order_key: Option<OrderKey> = None;
    for (number, text) in (0..).zip(texts) {
        let key = OrderKey::between(order_key.as_ref(), None);
        order_key = Some(key.clone());
        save.blocks.push(note_block(number, key, text));
    }
    save
}

/// A text whose block's payload, as the first block of the note, is `payload_bytes` long.
fn text_of_payload_length(payload_bytes: usize) -> String {
    let empty = payload(&Content::Block(note_block(
        0,
        OrderKey::between(None, None),
        String::new(),
    )))
    .len();
    let text = "x".repeat(payload_bytes - empty);
    let full = payload(&Content::Block(note_block(
        0,
        OrderKey::between(None, None),
        text.clone(),
    )));
    assert_eq!(full.len(), payload_bytes);
    text
}

fn opened(library_file: &Path) -> (Storage, PartWorkSender) {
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

fn queued_records(part_work: &PartWorkSender) -> Vec<ContentId> {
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
        Ok(PartWorkAnswer::ChangeQueue(rows)) => rows.into_iter().map(|row| row.change.id).collect(),
        other => panic!("the change queue is not read: {other:?}"),
    }
}

/// Runs the rounds of the device whose library file is `library_file` until it rests, starting a library.
fn first_device_syncs(
    server: &mut HarnessServer,
    library_file: &Path,
    keys: &mut TestKeyStore,
) -> (RoundDone, Vec<ContentId>) {
    let (storage, part_work) = opened(library_file);
    let (mut engine, app_end) = DeviceEngine::new(part_work.clone(), 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, keys),
            RoundEnd::AtRest,
        )
        .expect("the device syncs");
    (done, queued_records(&part_work))
}

fn rows_of_a_second_device(
    server: &mut HarnessServer,
    folder: &ScratchFolder,
    a_keys: &TestKeyStore,
) -> LibraryRows {
    let pulled_library = folder.path().join("b.sqlite");
    make_library_file(Save::default(), &pulled_library).expect("B's library");
    let mut b_keys = a_keys.another_device();
    sync_library_file(&pulled_library, &mut b_keys, server.contract(), 2)
        .expect("B joins A's library and pulls it");
    let (_storage, part_work) = opened(&pulled_library);
    LibraryRows::read(&part_work).expect("B's rows")
}

#[test]
fn a_block_too_large_to_seal_stays_queued_and_the_rest_reach_another_device() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-a-block-too-large").expect("a folder");
    let pushed_library = folder.path().join("a.sqlite");
    make_library_file(
        library_of_one_note(vec![
            text_of_payload_length(1_048_548),
            "A small block".to_owned(),
        ]),
        &pushed_library,
    )
    .expect("A's library");
    let mut a_keys = TestKeyStore::default();

    let (done, queued) = first_device_syncs(&mut server, &pushed_library, &mut a_keys);

    assert_eq!(done.statuses.last(), Some(&SyncStatus::UpToDate));
    assert_eq!(queued, [ContentId::Block(block_id(0))]);
    let rows = rows_of_a_second_device(&mut server, &folder, &a_keys);
    assert!(rows.live_note_holds("A small block"));
    let blocks: Vec<usize> = rows.notes.iter().map(|(_, blocks)| blocks.len()).collect();
    assert_eq!(blocks, [1]);
}

#[test]
fn blocks_past_one_push_of_sealed_bytes_go_in_two_pushes() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-past-a-push-of-bytes").expect("a folder");
    let pushed_library = folder.path().join("a.sqlite");
    let texts = (0..5)
        .map(|number| format!("{number}{}", "x".repeat(449_999)))
        .collect();
    make_library_file(library_of_one_note(texts), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();

    let (done, queued) = first_device_syncs(&mut server, &pushed_library, &mut a_keys);

    assert_eq!(done.pushes, 2);
    assert_eq!(queued, []);
    let rows = rows_of_a_second_device(&mut server, &folder, &a_keys);
    let blocks: Vec<usize> = rows.notes.iter().map(|(_, blocks)| blocks.len()).collect();
    assert_eq!(blocks, [5]);
}
