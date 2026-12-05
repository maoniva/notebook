use std::path::Path;

use notebook_store::{FilePart, StorageAnswer, StorageRequest, StoreError, Value};

use crate::support::{Asker, new_library, notebook_save};

const VERSION_13: &[u8] = include_bytes!("library-files/version-13.sqlite");

const TRYING_VERSION_1: FilePart = FilePart {
    name: "trying",
    steps: &["CREATE TABLE trying_rows (number INTEGER NOT NULL) STRICT;"],
};

const TRYING_VERSION_2: FilePart = FilePart {
    name: "trying",
    steps: &[
        "CREATE TABLE trying_rows (number INTEGER NOT NULL) STRICT;",
        "INSERT INTO trying_rows (number) VALUES (2);",
    ],
};

fn open_to_read(path: &Path, parts: Vec<FilePart>) -> (Asker, Result<StorageAnswer, StoreError>) {
    let mut asker = Asker::start_with_file_parts(parts);
    let answer = asker.ask(StorageRequest::OpenToRead(path.to_path_buf()));
    (asker, answer)
}

fn write_ahead_log_bytes(path: &Path) -> u64 {
    std::fs::metadata(path.with_file_name("library.sqlite-wal"))
        .map_or(0, |metadata| metadata.len())
}

#[test]
fn a_library_opened_to_read_is_read_and_left_as_it_was_and_a_write_to_it_fails() {
    let path = new_library();
    let mut writer = Asker::start_with_file_parts(vec![TRYING_VERSION_1]);
    assert_eq!(
        writer.ask(StorageRequest::Open(path.to_path_buf())),
        Ok(StorageAnswer::Opened)
    );
    writer
        .ask(StorageRequest::Save(Box::new(notebook_save(1, 2))))
        .expect("the notebook is saved");
    writer.close();
    let before = std::fs::read(&path).expect("the file reads");

    let (mut reader, answer) = open_to_read(&path, vec![TRYING_VERSION_1]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    assert_eq!(
        reader.in_part_work(|transaction| Ok(transaction
            .database()
            .run("SELECT count(*) FROM trying_rows", &[])?)),
        Ok(vec![vec![Value::Integer(0)]])
    );
    assert!(
        matches!(
            reader.ask(StorageRequest::Save(Box::new(notebook_save(2, 1)))),
            Err(StoreError::Database(_))
        ),
        "a save to a file opened to read fails"
    );
    assert!(
        matches!(
            reader.in_part_work(|transaction| Ok(transaction
                .database()
                .run("INSERT INTO trying_rows (number) VALUES (1)", &[])?)),
            Err(StoreError::Database(_))
        ),
        "part work that writes fails"
    );
    reader.close();

    assert_eq!(std::fs::read(&path).expect("the file reads"), before);
    assert_eq!(write_ahead_log_bytes(&path), 0);
}

#[test]
fn a_file_that_does_not_exist_or_is_empty_is_refused_and_left_as_it_was() {
    let missing = new_library();
    let (reader, answer) = open_to_read(&missing, vec![]);
    assert!(
        matches!(answer, Err(StoreError::Database(_))),
        "a missing file is refused, not {answer:?}"
    );
    reader.close();
    assert!(!missing.exists());

    let empty = new_library();
    std::fs::write(&empty, b"").expect("the empty file is made");
    let (reader, answer) = open_to_read(&empty, vec![]);
    assert_eq!(answer, Err(StoreError::NotALibrary));
    reader.close();
    assert_eq!(std::fs::read(&empty).expect("the file reads"), b"");
}

#[test]
fn a_library_of_an_older_version_is_refused_and_neither_upgraded_nor_copied() {
    let path = new_library();
    std::fs::write(&path, VERSION_13).expect("the saved file is copied");

    let (reader, answer) = open_to_read(&path, vec![]);
    let refusal = StoreError::OlderVersionToRead { file_version: 13 };
    assert_eq!(answer, Err(refusal.clone()));
    assert_eq!(
        refusal.to_string(),
        "the library file is version 13, older than version 14, and a file opened only to read is not upgraded"
    );
    reader.close();

    assert_eq!(std::fs::read(&path).expect("the file reads"), VERSION_13);
    assert!(!path.with_file_name("library-version-13.sqlite").exists());
}

#[test]
fn a_file_part_of_an_older_number_is_refused_and_its_steps_not_run() {
    let path = new_library();
    let mut writer = Asker::start_with_file_parts(vec![TRYING_VERSION_1]);
    assert_eq!(
        writer.ask(StorageRequest::Open(path.to_path_buf())),
        Ok(StorageAnswer::Opened)
    );
    writer.close();
    let before = std::fs::read(&path).expect("the file reads");

    let (reader, answer) = open_to_read(&path, vec![TRYING_VERSION_2]);
    let refusal = StoreError::OlderFilePartToRead {
        name: "trying".to_owned(),
        part_version: 1,
        known_version: 2,
    };
    assert_eq!(answer, Err(refusal.clone()));
    assert_eq!(
        refusal.to_string(),
        "the library file holds the part trying at version 1, older than version 2, and a file opened only to read \
         is not brought up to it"
    );
    reader.close();

    assert_eq!(std::fs::read(&path).expect("the file reads"), before);
}

fn trying_rows(asker: &Asker) -> Result<Vec<Vec<Value>>, StoreError> {
    asker.in_part_work(|transaction| {
        Ok(transaction
            .database()
            .run("SELECT count(*) FROM trying_rows", &[])?)
    })
}

fn add_trying_row(asker: &Asker) -> Result<Vec<Vec<Value>>, StoreError> {
    asker.in_part_work(|transaction| {
        Ok(transaction
            .database()
            .run("INSERT INTO trying_rows (number) VALUES (1)", &[])?)
    })
}

#[test]
fn a_library_a_writer_holds_open_is_read_as_the_writer_commits_and_the_writer_keeps_writing() {
    let path = new_library();
    let mut writer = Asker::start_with_file_parts(vec![TRYING_VERSION_1]);
    assert_eq!(
        writer.ask(StorageRequest::Open(path.to_path_buf())),
        Ok(StorageAnswer::Opened)
    );
    add_trying_row(&writer).expect("the writer adds a row");

    let (reader, answer) = open_to_read(&path, vec![TRYING_VERSION_1]);
    assert_eq!(answer, Ok(StorageAnswer::Opened));
    assert_eq!(trying_rows(&reader), Ok(vec![vec![Value::Integer(1)]]));
    add_trying_row(&writer).expect("the writer adds a row while the reader has the file open");
    assert_eq!(trying_rows(&reader), Ok(vec![vec![Value::Integer(2)]]));
    reader.close();

    add_trying_row(&writer).expect("the writer adds a row after the reader closed");
    assert_eq!(trying_rows(&writer), Ok(vec![vec![Value::Integer(3)]]));
    writer.close();
}
