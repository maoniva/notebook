use host_test::TestKeyStore;
use notebook_store::Save;
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{RoundEnding, SYNC_FILE_PART};
use notebook_sync_contract::ToEngine;
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundEnd, sync_library_file,
};
use notebook_test_support::{ScratchFolder, make_library_file};

use crate::opened_library::opened;

#[test]
fn a_round_whose_storage_fails_ends_in_a_failure_on_the_device() {
    let mut server = HarnessServer::default();
    let (storage, part_work) =
        start_storage_thread_with_file_parts(vec![SYNC_FILE_PART]).expect("a storage thread");
    let mut keys = TestKeyStore::default();
    let (mut engine, app_end) = DeviceEngine::new(part_work, 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("the round runs with no library file open");

    assert_eq!(done.endings, [RoundEnding::DeviceFailed]);
}

#[test]
fn a_round_that_leaves_a_library_the_server_no_longer_has_ends_without_a_failure() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/leaving-a-library-gone").expect("a folder");
    let older_library = folder.path().join("older.sqlite");
    make_library_file(Save::default(), &older_library).expect("the older device's library");
    let mut older_keys = TestKeyStore::default();
    sync_library_file(&older_library, &mut older_keys, server.contract(), 1)
        .expect("the older device starts a library");

    let younger_library = folder.path().join("younger.sqlite");
    make_library_file(Save::default(), &younger_library).expect("the younger device's library");
    let mut keys = TestKeyStore::default();
    let (storage, part_work) = opened(&younger_library);
    let (mut engine, app_end) = DeviceEngine::new(part_work, 2);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("the younger device starts a library of its own");
    let younger = engine.library().expect("the younger device's library");
    keys.share_items_with(&older_keys);
    server
        .memory()
        .expect("the in-memory server")
        .delete_library_by_hand(younger);
    engine.read_key_store_again();

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("the younger device joins the older library and leaves its own");

    assert_ne!(engine.library(), Some(younger));
    assert_eq!(done.endings, [RoundEnding::WithoutFailure]);
}
