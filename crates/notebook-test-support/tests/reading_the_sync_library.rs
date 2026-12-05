use host_test::TestKeyStore;
use notebook_model::{Id, NotebookId, Time};
use notebook_store::{NotebookToPut, Save};
use notebook_test_support::sync_harness::{HarnessServer, open_library_file, sync_library_file};
use notebook_test_support::{make_library_file, report_sync_library};

use crate::support::new_test_folder;

const CREATED: i64 = 1_763_500_000_000;

fn library_of_two_notebooks() -> Save {
    let notebook = |byte: u8, name: &str| NotebookToPut {
        id: NotebookId::new(Id::new(
            Time::from_unix_millis(CREATED),
            [byte, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        )),
        name: name.to_owned(),
        created: Time::from_unix_millis(CREATED),
    };
    Save {
        notebooks: vec![notebook(1, "Journal"), notebook(2, "Recipes")],
        ..Save::default()
    }
}

fn report(library_file: &std::path::Path) -> Result<String, String> {
    let mut out = Vec::new();
    report_sync_library(library_file, &mut out)?;
    Ok(String::from_utf8(out).expect("the report is text"))
}

#[test]
fn a_library_file_that_synced_reports_it_joined_and_the_records_it_agreed_on() {
    let folder = new_test_folder();
    let library_file = folder.path().join("library.sqlite");
    make_library_file(library_of_two_notebooks(), &library_file).expect("the library");
    let mut server = HarnessServer::default();
    sync_library_file(
        &library_file,
        &mut TestKeyStore::default(),
        server.contract(),
        1,
    )
    .expect("the library starts a library on the server and pushes its notebooks");
    let before = std::fs::read(&library_file).expect("the file reads");

    assert_eq!(
        report(&library_file),
        Ok("joined: 1\nagreed records: 2\n".to_owned())
    );
    assert_eq!(
        std::fs::read(&library_file).expect("the file reads"),
        before
    );
}

#[test]
fn an_empty_file_is_refused_and_left_empty() {
    let folder = new_test_folder();
    let library_file = folder.path().join("library.sqlite");
    std::fs::write(&library_file, b"").expect("the empty file");

    assert_eq!(
        report(&library_file),
        Err(format!(
            "{} cannot be read: the file is not a Notebook library",
            library_file.display()
        ))
    );
    assert_eq!(std::fs::read(&library_file).expect("the file reads"), b"");
}

#[test]
fn a_library_file_the_engine_holds_open_and_never_synced_reports_it_joined_nothing() {
    let folder = new_test_folder();
    let library_file = folder.path().join("library.sqlite");
    make_library_file(library_of_two_notebooks(), &library_file).expect("the library");
    let _held_open = open_library_file(&library_file).expect("the engine's file part is added");

    assert_eq!(
        report(&library_file),
        Ok("joined: 0\nagreed records: 0\n".to_owned())
    );
}

#[test]
fn a_library_file_without_the_engines_file_part_is_refused_and_not_given_it() {
    let folder = new_test_folder();
    let library_file = folder.path().join("library.sqlite");
    make_library_file(library_of_two_notebooks(), &library_file).expect("the library");
    let before = std::fs::read(&library_file).expect("the file reads");

    assert_eq!(
        report(&library_file),
        Err(format!(
            "{} cannot be read: the library file holds the part sync at version 0, older than version 2, and a \
             file opened only to read is not brought up to it",
            library_file.display()
        ))
    );
    assert_eq!(
        std::fs::read(&library_file).expect("the file reads"),
        before
    );
}

#[test]
fn a_library_file_that_does_not_exist_is_refused_and_not_made() {
    let folder = new_test_folder();
    let library_file = folder.path().join("library.sqlite");

    assert_eq!(
        report(&library_file),
        Err(format!("{} does not exist", library_file.display()))
    );
    assert!(!library_file.exists());
}
