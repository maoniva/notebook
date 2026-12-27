use std::path::Path;

use notebook_model::IgnoredWords;
use notebook_store::{ContentId, Save};
use notebook_test_support::make_library_file;
use notebook_test_support::sync_harness::{HarnessServer, sync_library_file};

use crate::another_device::{delete_from_the_server, signed_in_with_key};
use crate::notes::library_of_notes;
use crate::opened_library::{opened, queued_records, rows_of};
use crate::two_devices::{TwoDevices, save_to};

fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().map(|word| (*word).to_owned()).collect()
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
