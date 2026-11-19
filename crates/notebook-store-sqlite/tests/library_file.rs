use std::fmt::Write as _;

use notebook_store::{LIBRARY_FILE_VERSION, StorageAnswer, StorageRequest, StoreError};
use rusqlite::Connection;

use crate::support::{Asker, new_library_path};

const NOTEBOOK_RUST_APPLICATION_ID: i64 = 0x4E62_5273;

fn header_numbers(path: &std::path::Path) -> (i64, i64) {
    let connection = Connection::open(path).expect("the file opens");
    let read = |name: &str| -> i64 {
        connection
            .pragma_query_value(None, name, |row| row.get(0))
            .expect("the pragma reads")
    };
    (read("application_id"), read("user_version"))
}

fn sqlite_file(path: &std::path::Path, application_id: i64, user_version: i64) {
    let connection = Connection::open(path).expect("the file opens");
    connection
        .execute_batch("CREATE TABLE something (value INTEGER);")
        .expect("the table is made");
    connection
        .pragma_update(None, "application_id", application_id)
        .expect("the application id is set");
    connection
        .pragma_update(None, "user_version", user_version)
        .expect("the user version is set");
}

fn open(path: &std::path::Path) -> Result<StorageAnswer, StoreError> {
    Asker::start().ask(StorageRequest::Open(path.to_path_buf()))
}

#[test]
fn a_new_library_file_is_marked_with_its_application_id_and_version() {
    let path = new_library_path();
    Asker::open(&path).close();
    assert_eq!(LIBRARY_FILE_VERSION, 5);
    assert_eq!(header_numbers(&path), (NOTEBOOK_RUST_APPLICATION_ID, 5));
}

#[test]
fn a_library_file_opens_again() {
    let path = new_library_path();
    Asker::open(&path).close();
    Asker::open(&path).close();
}

#[test]
fn a_library_file_of_another_version_is_refused() {
    let path = new_library_path();
    sqlite_file(&path, NOTEBOOK_RUST_APPLICATION_ID, 2);
    let refusal = open(&path);
    assert_eq!(refusal, Err(StoreError::OtherVersion { file_version: 2 }));
    assert_eq!(
        refusal.unwrap_err().to_string(),
        "the library file is version 2, and this app reads only version 5"
    );
}

#[test]
fn a_sqlite_file_that_is_not_a_library_is_refused() {
    let path = new_library_path();
    sqlite_file(&path, 0x1234, 1);
    assert_eq!(open(&path), Err(StoreError::NotALibrary));
    let unmarked = new_library_path();
    sqlite_file(&unmarked, 0, 0);
    assert_eq!(open(&unmarked), Err(StoreError::NotALibrary));
    assert_eq!(
        StoreError::NotALibrary.to_string(),
        "the file is not a Notebook Rust library"
    );
}

#[test]
fn a_file_that_is_not_a_database_is_refused_with_sqlites_message() {
    let path = new_library_path();
    std::fs::write(
        &path,
        "plain text, long enough to fill the header of a database file",
    )
    .expect("written");
    let Err(StoreError::Database(error)) = open(&path) else {
        panic!("a file that is not a database is refused");
    };
    assert_eq!(error.to_string(), "file is not a database");
}

const SCHEMA_HASHES: [(i64, &str); 5] = [
    (1, "fa4a50df18f3a4ec"),
    (2, "bce2ca78d6165632"),
    (3, "e6f3fd0ad3d61921"),
    (4, "a6ebf59966f082e4"),
    (5, "47455a28176a84bc"),
];

fn fnv1a_64(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn schema_text(path: &std::path::Path) -> String {
    let connection = Connection::open(path).expect("the file opens");
    let mut statement = connection
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name")
        .expect("the schema query is prepared");
    let rows = statement
        .query_map([], |row| {
            let sql: Option<String> = row.get(3)?;
            Ok([
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get(2)?,
                sql.unwrap_or_default(),
            ])
        })
        .expect("the schema is read");
    let mut text = String::new();
    for row in rows {
        writeln!(text, "{}", row.expect("a schema row").join("\u{1f}")).expect("written");
    }
    text
}

#[test]
fn the_tables_cannot_change_while_the_version_number_stays_the_same() {
    let path = new_library_path();
    Asker::open(&path).close();
    let text = schema_text(&path);
    let hash = format!("{:016x}", fnv1a_64(&text));
    let last = SCHEMA_HASHES.last().expect("at least one version");
    assert!(
        *last == (LIBRARY_FILE_VERSION, hash.as_str()),
        "The tables of a new library file are:\n{text}\nTheir hash is {hash}. If the tables changed, raise \
         LIBRARY_FILE_VERSION in notebook-store and add ({}, \"{hash}\") to SCHEMA_HASHES. Never edit a line \
         that is already there.",
        LIBRARY_FILE_VERSION + 1
    );
}
