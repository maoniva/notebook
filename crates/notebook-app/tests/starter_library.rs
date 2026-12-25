use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

use host_test::{TestHost, linux_desktop_state};
use notebook_app::{ProgramApp, ProgramPlaces};
use notebook_test_support::{
    make_library_file, notes_of_lines, start_storage_that_answers_at_once,
};

use crate::support::{WINDOW, new_test_folder};

fn open_program(arguments: Vec<OsString>, places: ProgramPlaces<'_>) -> ProgramApp {
    let storage = start_storage_that_answers_at_once().expect("the storage thread starts");
    ProgramApp::open(storage, arguments, places, Instant::now()).expect("the library opens")
}

fn loaded_texts_on_opening(places: ProgramPlaces<'_>) -> Vec<String> {
    let opened = open_program(vec![OsString::from("/opt/notebook-ios")], places);
    let mut host = TestHost::new(opened.app, linux_desktop_state(WINDOW));
    host.refresh();
    host.app().with_loaded_run(|run| {
        run.blocks
            .iter()
            .map(|note_block| note_block.block.text().to_owned())
            .collect()
    })
}

fn starter_library_in(folder: &Path, text: &str) -> PathBuf {
    let starter = folder.join("NotebookRust.app/starter-library.sqlite");
    make_library_file(notes_of_lines(&[text]), &starter).expect("the starter library is made");
    starter
}

fn file_bytes(file: &Path) -> Vec<u8> {
    std::fs::read(file).expect("the file is read")
}

#[test]
fn with_no_library_in_place_the_starter_library_is_copied_into_the_data_folder_and_opened() {
    let test_folder = new_test_folder();
    let data_folder = test_folder.path().join("data");
    let starter = starter_library_in(test_folder.path(), "Starter note\nIts second line");
    let starter_bytes = file_bytes(&starter);

    let texts = loaded_texts_on_opening(ProgramPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&starter),
        emoji_font: None,
        system_font_files: None,
    });

    assert_eq!(texts, ["Starter note", "Its second line"]);
    assert!(data_folder.join("library.sqlite").is_file());
    assert_eq!(file_bytes(&starter), starter_bytes);
}

#[test]
fn a_library_already_in_place_is_opened_and_the_starter_library_is_not_copied() {
    let test_folder = new_test_folder();
    let data_folder = test_folder.path().join("data");
    let library = data_folder.join("library.sqlite");
    make_library_file(notes_of_lines(&["Written on the phone"]), &library)
        .expect("the library in place is made");
    let library_bytes = file_bytes(&library);
    let starter = starter_library_in(test_folder.path(), "Starter note");
    let places = ProgramPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&starter),
        emoji_font: None,
        system_font_files: None,
    };

    let opened = open_program(vec![OsString::from("/opt/notebook-ios")], places);
    assert_eq!(file_bytes(&library), library_bytes);
    drop(opened);

    assert_eq!(loaded_texts_on_opening(places), ["Written on the phone"]);
}

#[test]
fn with_no_starter_library_a_new_library_opens_with_a_first_note() {
    let test_folder = new_test_folder();
    let data_folder = test_folder.path().join("data");
    let no_starter = test_folder
        .path()
        .join("NotebookRust.app/starter-library.sqlite");

    let texts = loaded_texts_on_opening(ProgramPlaces {
        data_folder: Some(&data_folder),
        starter_library: Some(&no_starter),
        emoji_font: None,
        system_font_files: None,
    });

    assert_eq!(texts, [""]);
    assert!(data_folder.join("library.sqlite").is_file());
}

#[test]
fn a_named_library_file_is_opened_and_the_starter_library_is_not_copied() {
    let test_folder = new_test_folder();
    let named = test_folder.path().join("named.sqlite");
    let data_folder = test_folder.path().join("data");
    let starter = starter_library_in(test_folder.path(), "Starter note");

    let opened = open_program(
        vec![OsString::from("/opt/notebook-ios"), named.into()],
        ProgramPlaces {
            data_folder: Some(&data_folder),
            starter_library: Some(&starter),
            emoji_font: None,
            system_font_files: None,
        },
    );

    drop(opened);
    assert!(!data_folder.join("library.sqlite").exists());
}
