use host_contract::{ServiceRequest, ServiceResult};
use host_test::TestKeyStore;
use notebook_app::KeyStoreServices;
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{Content, ContentId, NoteToPut, NotebookToPut, Save};
use notebook_sync::{SyncAccess, payload, record_kind, record_name};
use notebook_sync_contract::{SyncStatus, ToEngine};
use notebook_test_support::sync_harness::{AppSide, DeviceEngine, HarnessServer, RoundEnd};
use notebook_test_support::{ScratchFolder, make_library_file};
use sync_protocol::{
    Cursor, Generation, LibraryKey, PullRequest, PushRequest, PushResult, RecordKind, RecordName,
    RecordPayload, RecordSave, Sequence, SignedIn, SyncServer, Writer,
};

use crate::support::{opened, queued_records, save};

const CREATED: i64 = 1_763_500_000_000;

fn id(bytes: [u8; 10]) -> Id {
    Id::new(Time::from_unix_millis(CREATED), bytes)
}

fn notebook_id() -> NotebookId {
    NotebookId::new(id([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn note_id() -> NoteId {
    NoteId::new(id([2, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn block_id() -> BlockId {
    BlockId::new(id([3, 0, 0, 0, 0, 0, 0, 0, 0, 0]))
}

fn note_block(text: &str) -> NoteBlock {
    NoteBlock {
        note: note_id(),
        block: Block::new(BlockParts {
            id: block_id(),
            order_key: OrderKey::between(None, None),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
        })
        .expect("a block"),
    }
}

fn library_of_one_block() -> Save {
    Save {
        notebooks: vec![NotebookToPut {
            id: notebook_id(),
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: note_id(),
            notebook: notebook_id(),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        blocks: vec![note_block("As first written")],
        ..Save::default()
    }
}

fn library_key(keys: &mut TestKeyStore, signed: SignedIn) -> LibraryKey {
    let store = KeyStoreServices::of_tests().library_keys_store();
    let ServiceResult::SecretsRead(secrets) = keys.answer(ServiceRequest::ReadSecrets { store })
    else {
        panic!("the key store reads its library keys");
    };
    let secret = secrets
        .into_iter()
        .find(|secret| secret.account == signed.library.to_text())
        .expect("the key store holds the library's key");
    let bytes: [u8; 16] = secret.bytes.0[1..]
        .try_into()
        .expect("a library key is 16 bytes");
    LibraryKey::new(bytes)
}

/// Saves on the server, as another device of a newer app would, a copy of the block in payload format 2.
fn save_a_copy_of_a_newer_format(server: &mut dyn SyncServer, signed: SignedIn, key: &LibraryKey) {
    let writer = Writer::parse("a-newer-device").expect("a writer");
    let access = SyncAccess::new(signed, key, writer.clone());
    let name = RecordName::parse(&record_name(ContentId::Block(block_id()))).expect("a name");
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
    let mut newer = payload(&Content::Block(note_block("Written by a newer app")));
    newer[0] = 2;
    let sealed = access
        .payload_key
        .seal([7; 12], &newer, name.as_str().as_bytes());
    let save = RecordSave {
        name,
        kind: RecordKind::parse(record_kind(ContentId::Block(block_id()))).expect("a kind"),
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
    make_library_file(library_of_one_block(), &library_file).expect("A's library");
    let mut keys = TestKeyStore::default();
    let (storage, part_work) = opened(&library_file);
    let (mut engine, app_end) = DeviceEngine::new(part_work.clone(), 1);
    app_end
        .send(ToEngine::Foreground)
        .expect("the engine takes messages");
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, &mut keys),
            RoundEnd::AtRest,
        )
        .expect("A starts a library and pushes its block");
    let signed = engine.signed_in().expect("A is signed in");
    let key = library_key(&mut keys, signed);
    save_a_copy_of_a_newer_format(server.contract(), signed, &key);
    save(
        &storage,
        Save {
            blocks: vec![note_block("Edited on A")],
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
    assert_eq!(queued_records(&part_work), [ContentId::Block(block_id())]);
    assert_eq!(done.statuses, [SyncStatus::Syncing, SyncStatus::UpToDate]);
}
