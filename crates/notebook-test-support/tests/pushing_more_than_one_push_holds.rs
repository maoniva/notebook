use host_test::TestKeyStore;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    NoteToPut, NotebookToPut, RequestNumber, Save, StorageAnswer, StorageRequest,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::SYNC_FILE_PART;
use notebook_sync_contract::{SyncStatus, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundEnd, sync_library_file,
};
use notebook_test_support::{LibraryRows, ScratchFolder, make_library_file};

const CREATED: i64 = 1_763_500_000_000;
const BLOCKS_IN_A_NOTE: u8 = 255;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn library_of_long_notes(notes: u8) -> Save {
    let notebook = NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    let mut save = Save {
        notebooks: vec![NotebookToPut {
            id: notebook,
            name: "Long notes".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        ..Save::default()
    };
    for note in 0..notes {
        let note_id = NoteId::new(id([2, note, 0, 0, 0, 0, 0, 0, 0, 0]));
        save.notes.push(NoteToPut {
            id: note_id,
            notebook,
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        });
        let mut order_key: Option<OrderKey> = None;
        for number in 0..BLOCKS_IN_A_NOTE {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            save.blocks.push(NoteBlock {
                note: note_id,
                block: Block::new(BlockParts {
                    id: BlockId::new(id([3, note, 0, number, 0, 0, 0, 0, 0, 0])),
                    order_key: key,
                    kind: Kind::Body,
                    indent: Indent::new(0).expect("an indent"),
                    text: format!("Block {number} of note {note}"),
                    spans: Vec::new(),
                })
                .expect("a block"),
            });
        }
    }
    save
}

fn opened(
    library_file: &std::path::Path,
) -> (notebook_store::Storage, notebook_store::PartWorkSender) {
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

fn rows_of(library_file: &std::path::Path) -> LibraryRows {
    let (_storage, part_work) = opened(library_file);
    LibraryRows::read(&part_work).expect("the rows")
}

#[test]
fn a_library_of_more_records_than_one_push_holds_reaches_another_device_whole() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-more-than-one-push-holds").expect("a folder");
    let pushed_library = folder.path().join("a.sqlite");
    make_library_file(library_of_long_notes(2), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    sync_library_file(&pushed_library, &mut a_keys, server.contract(), 1)
        .expect("A starts a library and pushes its 513 records");

    let pulled_library = folder.path().join("b.sqlite");
    make_library_file(Save::default(), &pulled_library).expect("B's library");
    let mut b_keys = a_keys.another_device();
    sync_library_file(&pulled_library, &mut b_keys, server.contract(), 2)
        .expect("B joins A's library and pulls it");

    let rows = rows_of(&pulled_library);
    let blocks: Vec<usize> = rows.notes.iter().map(|(_, blocks)| blocks.len()).collect();
    assert_eq!(blocks, [255, 255]);
    assert!(rows.live_note_holds("Block 254 of note 1"));
}

#[test]
fn a_round_with_more_records_than_eight_pushes_hold_says_up_to_date_once_it_has_pushed_them_all() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-more-than-eight-pushes-hold").expect("a folder");
    let pushed_library = folder.path().join("a.sqlite");
    make_library_file(library_of_long_notes(13), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    let (storage, part_work) = opened(&pushed_library);
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut a_keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library and pushes its 3,329 records");
    assert_eq!(done.statuses, [SyncStatus::Syncing, SyncStatus::UpToDate]);
    assert_eq!(done.records_pushed, 3_329);

    let pulled_library = folder.path().join("b.sqlite");
    make_library_file(Save::default(), &pulled_library).expect("B's library");
    let mut b_keys = a_keys.another_device();
    sync_library_file(&pulled_library, &mut b_keys, server.contract(), 2)
        .expect("B joins A's library and pulls it");
    let blocks: Vec<usize> = rows_of(&pulled_library)
        .notes
        .iter()
        .map(|(_, blocks)| blocks.len())
        .collect();
    assert_eq!(blocks, [255; 13]);
}

#[test]
fn the_records_of_a_push_are_stored_at_most_64_to_a_piece_of_part_work() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-stored-in-pieces").expect("a folder");
    let pushed_library = folder.path().join("a.sqlite");
    make_library_file(library_of_long_notes(1), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    let (storage, part_work) = opened(&pushed_library);
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    let part_work_times = engine.time_part_work();
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut a_keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library and pushes its 257 records");

    assert_eq!((done.pushes, done.records_pushed), (1, 257));
    let pieces: Vec<usize> = part_work_times
        .taken()
        .iter()
        .filter(|(piece, _)| piece.kind == "RecordsPushed" && piece.records > 0)
        .map(|(piece, _)| piece.records)
        .collect();
    assert_eq!(pieces, [64, 64, 64, 64, 1]);
}
