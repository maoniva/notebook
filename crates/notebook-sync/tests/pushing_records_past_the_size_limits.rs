use std::path::Path;

use host_test::TestKeyStore;
use notebook_store::{Content, ContentId, Save};
use notebook_sync::payload;
use notebook_sync_contract::SyncStatus;
use notebook_test_support::sync_harness::{
    AppSide, HarnessServer, RoundDone, RoundEnd, sync_library_file,
};
use notebook_test_support::{LibraryRows, ScratchFolder, make_library_file};

use crate::notes::{block_id, library_of, note_block, note_of_blocks};
use crate::opened_library::{opened, queued_records};
use crate::two_devices::engine_in_foreground;

fn library_of_one_note_of(texts: Vec<String>) -> Save {
    library_of(note_of_blocks(0, texts))
}

fn text_of_payload_length(payload_bytes: usize) -> String {
    let empty = payload(&Content::Block(note_block(0, 0, ""))).len();
    let text = "x".repeat(payload_bytes - empty);
    let full = payload(&Content::Block(note_block(0, 0, &text)));
    assert_eq!(full.len(), payload_bytes);
    text
}

fn first_device_syncs(
    server: &mut HarnessServer,
    library_file: &Path,
    keys: &mut TestKeyStore,
) -> (RoundDone, Vec<ContentId>) {
    let (storage, part_work) = opened(library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work.clone(), 1);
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
        library_of_one_note_of(vec![
            text_of_payload_length(1_048_548),
            "A small block".to_owned(),
        ]),
        &pushed_library,
    )
    .expect("A's library");
    let mut a_keys = TestKeyStore::default();

    let (done, queued) = first_device_syncs(&mut server, &pushed_library, &mut a_keys);

    assert_eq!(done.statuses.last(), Some(&SyncStatus::UpToDate));
    assert_eq!(queued, [ContentId::Block(block_id(0, 0))]);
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
    make_library_file(library_of_one_note_of(texts), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();

    let (done, queued) = first_device_syncs(&mut server, &pushed_library, &mut a_keys);

    assert_eq!(done.pushes, 2);
    assert_eq!(queued, []);
    let rows = rows_of_a_second_device(&mut server, &folder, &a_keys);
    let blocks: Vec<usize> = rows.notes.iter().map(|(_, blocks)| blocks.len()).collect();
    assert_eq!(blocks, [5]);
}
