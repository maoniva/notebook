use std::path::Path;

use host_test::TestKeyStore;
use notebook_store::ContentId;
use notebook_sync::{SyncAccess, record_kind, record_name};
use notebook_test_support::sync_harness::{AppSide, HarnessServer, RoundEnd, library_key};
use sync_protocol::{
    Cursor, Generation, LibraryKey, PullReply, PullRequest, PushRequest, PushResult,
    RecordDeletion, RecordKind, RecordName, RecordPayload, RecordSave, Sequence, SignedIn,
    SyncServer, Version, Writer,
};

use crate::opened_library::opened;
use crate::two_devices::engine_in_foreground;

/// What the device of `library_file`, whose seed is `seed`, is signed in with, once it has synced, and the key of its
/// library.
pub fn signed_in_with_key(
    library_file: &Path,
    keys: &mut TestKeyStore,
    server: &mut HarnessServer,
    seed: u8,
) -> (SignedIn, LibraryKey) {
    let (storage, part_work) = opened(library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work, seed);
    engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, keys),
            RoundEnd::AtRest,
        )
        .expect("the device syncs");
    let signed = engine.signed_in().expect("the device is signed in");
    let key = library_key(keys, signed.library).expect("the key store holds the library's key");
    (signed, key)
}

fn name_of(record: ContentId) -> RecordName {
    RecordName::parse(&record_name(record)).expect("a name")
}

fn first_page(server: &mut dyn SyncServer, signed: SignedIn) -> PullReply {
    let start = Cursor {
        generation: Generation::SMALLEST,
        seq: Sequence::SMALLEST,
        floor: Sequence::SMALLEST,
    };
    server
        .pull(signed, &PullRequest { cursor: start })
        .expect("the server answers a pull")
}

fn version_in(page: &PullReply, record: ContentId) -> Option<Version> {
    let name = name_of(record);
    let mut held = page.records.iter().filter(|held| held.name == name);
    held.next().map(|held| held.version)
}

/// Saves `payload` as `record` over the server's copy, as a device of the same library that wrote it would.
pub fn save_as_another_device(
    server: &mut dyn SyncServer,
    signed: SignedIn,
    key: &LibraryKey,
    record: ContentId,
    payload: &[u8],
) {
    let writer = Writer::parse("a-newer-device").expect("a writer");
    let access = SyncAccess::new(signed, key, writer.clone());
    let page = first_page(server, signed);
    let version = version_in(&page, record).expect("the server holds the record");
    let name = name_of(record);
    let sealed = access
        .payload_key
        .seal([7; 12], payload, name.as_str().as_bytes());
    let save = RecordSave {
        name,
        kind: RecordKind::parse(record_kind(record)).expect("a kind"),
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

/// Deletes `record` from the server, which no device does for the library's settings.
pub fn delete_from_the_server(server: &mut dyn SyncServer, signed: SignedIn, record: ContentId) {
    let page = first_page(server, signed);
    let version = version_in(&page, record).expect("the server holds the record");
    let deletion = RecordDeletion {
        name: name_of(record),
        expected_version: Some(version),
    };
    let reply = server
        .push(
            signed,
            &PushRequest::new(page.cursor.generation, Vec::new(), vec![deletion]).expect("a push"),
        )
        .expect("the server answers a push");
    assert!(matches!(reply.results[..], [PushResult::Deleted { .. }]));
}
