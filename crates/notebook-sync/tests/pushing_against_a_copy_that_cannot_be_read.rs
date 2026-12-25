use host_test::TestKeyStore;
use notebook_store::{Content, ContentId, Save};
use notebook_sync::payload;
use notebook_sync_contract::SyncStatus;
use notebook_test_support::sync_harness::{AppSide, HarnessServer, RoundEnd, library_key};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{LibraryKey, SignedIn, SyncServer};

use crate::another_device::{save_as_another_device, signed_in_with_key};
use crate::notes::{block_id, library_of_a_note, note_block};
use crate::opened_library::{opened, queued_records, rows_of, save};
use crate::two_devices::{TwoDevices, engine_in_foreground, save_to};

fn save_a_copy_of_a_newer_format(server: &mut dyn SyncServer, signed: SignedIn, key: &LibraryKey) {
    let mut newer = payload(&Content::Block(note_block(0, 0, "Written by a newer app")));
    newer[0] = u8::MAX;
    save_as_another_device(
        server,
        signed,
        key,
        ContentId::Block(block_id(0, 0)),
        &newer,
    );
}

#[test]
fn an_edit_whose_conflict_cannot_be_read_is_pushed_once_in_a_round_and_stays_queued() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/pushing-against-a-newer-format").expect("a folder");
    let library_file = folder.path().join("a.sqlite");
    make_library_file(library_of_a_note(&["As first written"]), &library_file)
        .expect("A's library");
    let mut keys = TestKeyStore::default();
    let (storage, part_work) = opened(&library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work.clone(), 1);
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library and pushes its block");
    let signed = engine.signed_in().expect("A is signed in");
    let key =
        library_key(&mut keys, signed.library).expect("the key store holds the library's key");
    save_a_copy_of_a_newer_format(server.contract(), signed, &key);
    save(
        &storage,
        Save {
            blocks: vec![note_block(0, 0, "Edited on A")],
            ..Save::default()
        },
    );

    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRestWithRequestsTaking(600),
        )
        .expect("A syncs its edit");

    assert_eq!(done.pushes, 1);
    assert_eq!(
        queued_records(&part_work),
        [ContentId::Block(block_id(0, 0))]
    );
    assert_eq!(done.statuses, [SyncStatus::Syncing, SyncStatus::UpToDate]);
}

#[test]
fn a_block_in_a_format_a_build_does_not_know_is_passed_over_and_the_rest_still_syncs() {
    let mut server = HarnessServer::default();
    let mut devices = TwoDevices::synced(
        &mut server,
        "tests/pulling-a-newer-format",
        library_of_a_note(&["As first written", "Milk"]),
    );
    let (signed, key) = signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);
    save_a_copy_of_a_newer_format(server.contract(), signed, &key);
    save_to(
        &devices.a_library,
        Save {
            blocks: vec![note_block(0, 1, "Oat milk")],
            ..Save::default()
        },
    );
    devices.a_syncs(&mut server);

    devices.b_syncs(&mut server);

    let rows = rows_of(&devices.b_library);
    assert!(rows.live_note_holds("As first written"));
    assert!(rows.live_note_holds("Oat milk"));
    assert!(!rows.live_note_holds("Written by a newer app"));
}
