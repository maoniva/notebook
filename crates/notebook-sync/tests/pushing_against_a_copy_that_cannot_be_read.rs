use host_test::TestKeyStore;
use notebook_store::{Content, ContentId, Save};
use notebook_sync::{SyncAccess, payload, record_kind, record_name};
use notebook_sync_contract::SyncStatus;
use notebook_test_support::sync_harness::{AppSide, HarnessServer, RoundEnd, library_key};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{
    Cursor, Generation, LibraryKey, PullRequest, PushRequest, PushResult, RecordKind, RecordName,
    RecordPayload, RecordSave, Sequence, SignedIn, SyncServer, Writer,
};

use crate::notes::{block_id, library_of_a_note, note_block};
use crate::opened_library::{opened, queued_records, save};
use crate::two_devices::engine_in_foreground;

fn save_a_copy_of_a_newer_format(server: &mut dyn SyncServer, signed: SignedIn, key: &LibraryKey) {
    let writer = Writer::parse("a-newer-device").expect("a writer");
    let access = SyncAccess::new(signed, key, writer.clone());
    let name = RecordName::parse(&record_name(ContentId::Block(block_id(0, 0)))).expect("a name");
    let start = Cursor {
        generation: Generation::SMALLEST,
        seq: Sequence::SMALLEST,
        floor: Sequence::SMALLEST,
    };
    let page = server
        .pull(signed, &PullRequest { cursor: start })
        .expect("the server answers a pull");
    let version = page
        .records
        .iter()
        .find(|record| record.name == name)
        .map(|record| record.version)
        .expect("the server holds the block");
    let mut newer = payload(&Content::Block(note_block(0, 0, "Written by a newer app")));
    newer[0] = 2;
    let sealed = access
        .payload_key
        .seal([7; 12], &newer, name.as_str().as_bytes());
    let save = RecordSave {
        name,
        kind: RecordKind::parse(record_kind(ContentId::Block(block_id(0, 0)))).expect("a kind"),
        parent: None,
        writer,
        expected_version: Some(version),
        payload: RecordPayload::new(sealed).expect("a payload"),
    };
    let reply = server
        .push(
            signed,
            &PushRequest::new(page.cursor.generation, vec![save], Vec::new()).expect("a push"),
        )
        .expect("the server answers a push");
    assert!(matches!(reply.results[..], [PushResult::Saved { .. }]));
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
