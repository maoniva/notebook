use std::ffi::OsString;
use std::path::Path;
use std::time::Instant;

use host_test::{TestHost, linux_desktop_state};
use notebook_app::{LibraryPlaces, ProgramApp};
use notebook_test_support::{make_library_file, note_of_lines, start_storage_that_answers_at_once};

use crate::support::{WINDOW, new_test_folder};

fn loaded_texts_on_opening(places: LibraryPlaces<'_>) -> Vec<String> {
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let opened = ProgramApp::open(
        storage,
        [OsString::from("/opt/notebook-ios")],
        places,
        Instant::now(),
    )
    .expect("the library opens");
    let mut host = TestHost::new(opened.app, linux_desktop_state(WINDOW));
    host.refresh();
    host.app()
        .loaded_run()
        .blocks
        .iter()
        .map(|note_block| note_block.block.text().to_owned())
        .collect()
}

fn starter_library_of(text: &str) -> std::path::PathBuf {
    let starter = new_test_folder().join("NotebookRust.app/starter-library.sqlite");
    make_library_file(note_of_lines(text), &starter).expect("the starter library is made");
    starter
}

fn file_bytes(file: &Path) -> Vec<u8> {
    std::fs::read(file).expect("the file is read")
}

#[test]
fn with_no_library_in_place_the_starter_library_is_copied_into_the_data_folder_and_opened() {
    let data_folder = new_test_folder().join("data");
    let starter = starter_library_of("Starter note\nIts second line");
    let starter_bytes = file_bytes(&starter);

    let texts = loaded_texts_on_opening(LibraryPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&starter),
    });

    assert_eq!(texts, ["Starter note", "Its second line"]);
    assert!(data_folder.join("library.sqlite").is_file());
    assert_eq!(file_bytes(&starter), starter_bytes);
}

#[test]
fn a_library_already_in_place_is_opened_and_the_starter_library_is_not_copied() {
    let data_folder = new_test_folder().join("data");
    let library = data_folder.join("library.sqlite");
    make_library_file(note_of_lines("Written on the phone"), &library)
        .expect("the library in place is made");
    let library_bytes = file_bytes(&library);
    let starter = starter_library_of("Starter note");

    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    let opened = ProgramApp::open(
        storage,
        [OsString::from("/opt/notebook-ios")],
        LibraryPlaces {
            data_folder: Some(&data_folder),
            starter_library: Some(&starter),
        },
        Instant::now(),
    )
    .expect("the library opens");
    assert_eq!(file_bytes(&library), library_bytes);
    drop(opened);

    let texts = loaded_texts_on_opening(LibraryPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&starter),
    });
    assert_eq!(texts, ["Written on the phone"]);
}

#[test]
fn with_no_starter_library_a_new_library_opens_with_a_first_note() {
    let data_folder = new_test_folder().join("data");
    let no_starter = new_test_folder().join("NotebookRust.app/starter-library.sqlite");

    let texts = loaded_texts_on_opening(LibraryPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&no_starter),
    });

    assert_eq!(texts, [""]);
    assert!(data_folder.join("library.sqlite").is_file());
}

#[test]
fn a_named_library_file_is_opened_and_the_starter_library_is_not_copied() {
    let folder = new_test_folder();
    let named = folder.join("named.sqlite");
    let data_folder = folder.join("data");
    let starter = starter_library_of("Starter note");
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");

    let opened = ProgramApp::open(
        storage,
        [OsString::from("/opt/notebook-ios"), named.into()],
        LibraryPlaces {
            data_folder: Some(&data_folder),
            starter_library: Some(&starter),
        },
        Instant::now(),
    );

    opened.expect("the named library opens");
    assert!(!data_folder.join("library.sqlite").exists());
}
