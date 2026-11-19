use crate::database::{Database, Value};
use crate::error::StoreError;

/// The library file version, raised by hand whenever the tables change.
///
/// A file with another version is refused, never misread. A test in `notebook-store-sqlite` fails when the tables
/// change while this number does not.
pub const LIBRARY_FILE_VERSION: i64 = 3;

const APPLICATION_ID: i64 = 0x4E62_5273;
const TABLES: &str = include_str!("schema.sql");

/// Checks that the file behind `database` is a library of [`LIBRARY_FILE_VERSION`], makes the tables in a new file,
/// and sets the pragmas every connection needs.
pub fn open_library_file(database: &mut impl Database) -> Result<(), StoreError> {
    let application_id = read_integer_pragma(database, "application_id")?;
    let file_version = read_integer_pragma(database, "user_version")?;
    match (application_id, file_version) {
        (0, 0) => make_tables(database)?,
        (APPLICATION_ID, LIBRARY_FILE_VERSION) => {}
        (APPLICATION_ID, file_version) => return Err(StoreError::OtherVersion { file_version }),
        _ => return Err(StoreError::NotALibrary),
    }
    database.set_pragma("foreign_keys", Value::Text("ON".to_owned()))?;
    database.set_pragma("journal_mode", Value::Text("WAL".to_owned()))?;
    database.set_pragma("synchronous", Value::Text("NORMAL".to_owned()))?;
    Ok(())
}

fn read_integer_pragma(database: &mut impl Database, name: &str) -> Result<i64, StoreError> {
    match database.read_pragma(name)? {
        Value::Integer(value) => Ok(value),
        other => Err(StoreError::BadRow(format!(
            "the pragma {name} holds {other:?}"
        ))),
    }
}

fn make_tables(database: &mut impl Database) -> Result<(), StoreError> {
    in_write_transaction(database, |database| {
        let existing = database.run("SELECT count(*) FROM sqlite_schema", &[])?;
        if existing != [vec![Value::Integer(0)]] {
            return Err(StoreError::NotALibrary);
        }
        database.run_batch(TABLES)?;
        database.set_pragma("application_id", Value::Integer(APPLICATION_ID))?;
        database.set_pragma("user_version", Value::Integer(LIBRARY_FILE_VERSION))?;
        Ok(())
    })
}

/// Runs `work` in an immediate transaction, which takes the write lock at once, committing when it succeeds and
/// rolling back when it fails.
pub fn in_write_transaction<D: Database, T>(
    database: &mut D,
    work: impl FnOnce(&mut D) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    in_transaction(database, "BEGIN IMMEDIATE", work)
}

/// Runs `work` in a transaction that only reads, so everything it reads comes from one moment of the file.
pub fn in_read_transaction<D: Database, T>(
    database: &mut D,
    work: impl FnOnce(&mut D) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    in_transaction(database, "BEGIN", work)
}

fn in_transaction<D: Database, T>(
    database: &mut D,
    begin: &str,
    work: impl FnOnce(&mut D) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    database.run_batch(begin)?;
    let result = work(database).and_then(|result| {
        database.run_batch("COMMIT")?;
        Ok(result)
    });
    if result.is_err() {
        database.run_batch("ROLLBACK")?;
    }
    result
}
