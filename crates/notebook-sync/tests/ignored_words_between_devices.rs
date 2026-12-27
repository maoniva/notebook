use std::path::Path;

use host_test::TestKeyStore;
use notebook_model::IgnoredWords;
use notebook_store::{ContentId, Save};
use notebook_sync::RoundEnding;
use notebook_test_support::sync_harness::{AppSide, HarnessServer, RoundEnd, sync_library_file};
use notebook_test_support::{ScratchFolder, make_library_file};

use crate::another_device::{
    bytes_on_the_server, delete_from_the_server, save_a_record_of_a_later_kind, signed_in_with_key,
};
use crate::notes::{library_of_notes, note_block};
use crate::opened_library::{opened, queued_records, rows_of, stored_cursor};
use crate::sync_file_part::leave_as_the_build_before_ignored_words;
use crate::two_devices::{TwoDevices, engine_in_foreground, save_to};

fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().collect()
}

fn ignore(library_file: &Path, words: &[&str]) {
    let save = Save {
        ignored_words: ignoring(words),
        ..Save::default()
    };
    save_to(library_file, save);
}

fn synced(server: &mut HarnessServer, folder: &str) -> TwoDevices {
    TwoDevices::synced(server, folder, library_of_notes(&[1]))
}

#[test]
fn words_ignored_on_two_devices_before_either_syncs_are_both_kept_on_both() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/ignored-words-on-two-devices");
    ignore(&devices.a_library, &["recieve"]);
    ignore(&devices.b_library, &["teh", "Teh"]);

    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    let every_word = ignoring(&["Teh", "recieve", "teh"]);
    for library_file in [&devices.a_library, &devices.b_library] {
        assert_eq!(rows_of(library_file).ignored_words, every_word);
        let (_storage, part_work) = opened(library_file);
        assert_eq!(queued_records(&part_work), []);
    }
}

#[test]
fn a_device_that_joins_a_library_keeps_its_own_ignored_words_beside_the_librarys() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/ignored-words-of-a-device-that-joins");
    ignore(&devices.a_library, &["recieve"]);
    devices.a_syncs(&mut server);
    let c_library = devices.a_library.with_file_name("c.sqlite");
    make_library_file(Save::default(), &c_library).expect("C's library");
    ignore(&c_library, &["teh"]);
    let mut c_keys = devices.a_keys.another_device();

    sync_library_file(&c_library, &mut c_keys, server.contract(), 3).expect("C joins");
    devices.a_syncs(&mut server);

    let both = ignoring(&["recieve", "teh"]);
    assert_eq!(rows_of(&c_library).ignored_words, both);
    assert_eq!(rows_of(&devices.a_library).ignored_words, both);
}

#[test]
fn ignored_words_the_server_deleted_stay_and_are_pushed_anew() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/ignored-words-deleted-on-the-server");
    ignore(&devices.b_library, &["teh"]);
    devices.b_syncs(&mut server);
    let (signed, _key) =
        signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);
    delete_from_the_server(server.contract(), signed, ContentId::IgnoredWords);

    devices.b_syncs(&mut server);
    devices.a_syncs(&mut server);

    assert_eq!(
        rows_of(&devices.b_library).ignored_words,
        ignoring(&["teh"])
    );
    assert_eq!(
        rows_of(&devices.a_library).ignored_words,
        ignoring(&["teh"])
    );
}

#[test]
fn the_server_holds_no_ignored_word_in_the_clear() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/ignored-words-sealed");
    ignore(&devices.a_library, &["recieve"]);
    let (signed, _key) =
        signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);

    let bytes = bytes_on_the_server(server.contract(), signed, ContentId::IgnoredWords);

    assert!(!bytes.windows(7).any(|part| part == b"recieve"));
}

#[test]
fn a_record_of_a_kind_this_build_cannot_name_is_passed_over_and_the_rest_is_taken_in() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/a-record-of-a-later-kind");
    let (signed, _key) =
        signed_in_with_key(&devices.a_library, &mut devices.a_keys, &mut server, 1);
    save_a_record_of_a_later_kind(server.contract(), signed);
    let edit = Save {
        blocks: vec![note_block(0, 0, "Edited on A")],
        ..Save::default()
    };
    save_to(&devices.a_library, edit);
    devices.a_syncs(&mut server);

    devices.b_syncs(&mut server);

    assert!(rows_of(&devices.b_library).live_note_holds("Edited on A"));
    let cursor_of = |library_file: &Path| {
        let (_storage, part_work) = opened(library_file);
        assert_eq!(queued_records(&part_work), []);
        stored_cursor(&part_work).expect("a cursor").seq.get()
    };
    let before = cursor_of(&devices.b_library);
    devices.b_syncs(&mut server);
    assert_eq!(cursor_of(&devices.b_library), before);
    assert_eq!(cursor_of(&devices.a_library), before);
}

#[test]
fn a_device_updated_after_it_passed_over_the_ignored_words_takes_them_in() {
    let mut server = HarnessServer::default();
    let mut devices = synced(&mut server, "tests/ignored-words-after-an-update");
    ignore(&devices.a_library, &["recieve"]);
    devices.a_syncs(&mut server);
    devices.b_syncs(&mut server);
    leave_as_the_build_before_ignored_words(&devices.b_library);
    let before = rows_of(&devices.b_library);
    assert_eq!(before.ignored_words, IgnoredWords::default());

    devices.b_syncs(&mut server);

    let after = rows_of(&devices.b_library);
    assert_eq!(after.ignored_words, ignoring(&["recieve"]));
    assert_eq!(after.notes, before.notes);
    let (_storage, part_work) = opened(&devices.b_library);
    assert_eq!(queued_records(&part_work), []);
}

#[test]
fn a_device_updated_after_it_joined_and_before_it_pushed_keeps_and_pushes_its_notes() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/updated-between-joining-and-pushing").expect("a folder");
    let a_library = folder.path().join("a.sqlite");
    let b_library = folder.path().join("b.sqlite");
    make_library_file(Save::default(), &a_library).expect("A's library");
    make_library_file(library_of_notes(&[1]), &b_library).expect("B's library");
    let mut a_keys = TestKeyStore::default();
    let mut b_keys = TestKeyStore::default();
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A starts a library");
    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B starts its own");
    b_keys.share_items_with(&a_keys);
    join_and_crash_before_pulling(&b_library, &mut b_keys, &mut server);
    leave_as_the_build_before_ignored_words(&b_library);

    sync_library_file(&b_library, &mut b_keys, server.contract(), 2).expect("B syncs");
    sync_library_file(&a_library, &mut a_keys, server.contract(), 1).expect("A syncs");

    for library_file in [&b_library, &a_library] {
        assert!(rows_of(library_file).live_note_holds("Block 0 of note 0"));
    }
}

fn join_and_crash_before_pulling(
    library_file: &Path,
    keys: &mut TestKeyStore,
    server: &mut HarnessServer,
) {
    let (storage, part_work) = opened(library_file);
    let (mut engine, _app_end) = engine_in_foreground(part_work, 2);
    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Storage(&storage, keys),
            RoundEnd::CrashBeforePartWork("ReadCursor"),
        )
        .expect("the round runs");
    assert!(done.crashed);
    assert_eq!(done.endings, [] as [RoundEnding; 0]);
}
