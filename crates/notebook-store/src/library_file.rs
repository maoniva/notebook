use std::path::{Path, PathBuf};

use crate::database::{Database, Value};
use crate::error::StoreError;

/// The library file version, raised by hand whenever the tables change, each time with an upgrade step from the
/// version before, which no later change edits.
///
/// A file of an older version is upgraded to it, one step at a time; a file of a newer one is refused, never misread.
/// A test in `notebook-store-sqlite` fails when the tables change while this number does not.
pub const LIBRARY_FILE_VERSION: i64 = 19;

const APPLICATION_ID: i64 = 0x4E62_5273;
const TABLES: &str = include_str!("schema.sql");

/// A fingerprint of the tables a new library file is made with.
///
/// It is the 32-bit FNV-1a hash of their SQL, which differs between two branches that raised
/// [`LIBRARY_FILE_VERSION`] to one number for different tables.
#[must_use]
pub fn library_file_tables_fingerprint() -> u32 {
    TABLES.bytes().fold(0x811c_9dc5, |hash: u32, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

const UPGRADE_STEPS: [(i64, &str); 15] = [
    (4, include_str!("upgrades/from_version_4.sql")),
    (5, include_str!("upgrades/from_version_5.sql")),
    (6, include_str!("upgrades/from_version_6.sql")),
    (7, include_str!("upgrades/from_version_7.sql")),
    (8, include_str!("upgrades/from_version_8.sql")),
    (9, include_str!("upgrades/from_version_9.sql")),
    (10, include_str!("upgrades/from_version_10.sql")),
    (11, include_str!("upgrades/from_version_11.sql")),
    (12, include_str!("upgrades/from_version_12.sql")),
    (13, include_str!("upgrades/from_version_13.sql")),
    (14, include_str!("upgrades/from_version_14.sql")),
    (15, include_str!("upgrades/from_version_15.sql")),
    (16, include_str!("upgrades/from_version_16.sql")),
    (17, include_str!("upgrades/from_version_17.sql")),
    (18, include_str!("upgrades/from_version_18.sql")),
];

/// Checks that the file behind `database` is a library of [`LIBRARY_FILE_VERSION`], makes the tables in a new file,
/// upgrades a file of an older version, and sets the pragmas every connection needs.
///
/// Before upgrading the file at `path`, a copy of it is kept beside it, named with the version it had.
pub fn open_library_file(database: &mut impl Database, path: &Path) -> Result<(), StoreError> {
    let application_id = read_integer_pragma(database, "application_id")?;
    let file_version = read_integer_pragma(database, "user_version")?;
    match (application_id, file_version) {
        (0, 0) => make_tables(database)?,
        (APPLICATION_ID, LIBRARY_FILE_VERSION) => {}
        (APPLICATION_ID, file_version) if file_version > LIBRARY_FILE_VERSION => {
            return Err(StoreError::NewerVersion { file_version });
        }
        (APPLICATION_ID, file_version) => upgrade(database, path, file_version)?,
        _ => return Err(StoreError::NotALibrary),
    }
    database.set_pragma("foreign_keys", Value::Text("ON".to_owned()))?;
    database.set_pragma("journal_mode", Value::Text(if cfg!(target_os = "emscripten") { "MEMORY" } else { "WAL" }.to_owned()))?;
    database.set_pragma("synchronous", Value::Text("NORMAL".to_owned()))?;
    database.set_pragma("wal_autocheckpoint", Value::Integer(0))?;
    Ok(())
}

/// Checks, changing nothing, that the file behind `database` is a library of [`LIBRARY_FILE_VERSION`], for a file
/// opened only to read.
pub fn check_library_file_to_read(database: &mut impl Database) -> Result<(), StoreError> {
    let application_id = read_integer_pragma(database, "application_id")?;
    let file_version = read_integer_pragma(database, "user_version")?;
    match (application_id, file_version) {
        (APPLICATION_ID, LIBRARY_FILE_VERSION) => Ok(()),
        (APPLICATION_ID, file_version) if file_version > LIBRARY_FILE_VERSION => {
            Err(StoreError::NewerVersion { file_version })
        }
        (APPLICATION_ID, file_version) => Err(StoreError::OlderVersionToRead { file_version }),
        _ => Err(StoreError::NotALibrary),
    }
}

/// How large the write-ahead log may grow before the storage thread, with nothing else to do, moves it into the file:
/// SQLite's own default of 1,000 pages of 4 KiB.
pub const IDLE_WRITE_AHEAD_LOG_LIMIT: u64 = 4 * 1024 * 1024;

/// How large the log may grow while requests keep arriving, before the storage thread moves it into the file between
/// two of them all the same.
pub const BUSY_WRITE_AHEAD_LOG_LIMIT: u64 = 16 * 1024 * 1024;

/// Moves the write-ahead log into the file and empties it, when it has passed `limit` bytes.
///
/// SQLite's own checkpoint is switched off when the file opens, because it runs inside the commit that passes its
/// limit, so a request the interface waits for would wait for it too.
pub fn checkpoint_past(database: &mut impl Database, limit: u64) -> Result<(), StoreError> {
    if database.write_ahead_log_bytes()? > limit {
        database.run("PRAGMA wal_checkpoint(TRUNCATE)", &[])?;
    }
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

/// The oldest version a file can be upgraded from.
pub const OLDEST_UPGRADABLE_VERSION: i64 = UPGRADE_STEPS[0].0;

fn upgrade(database: &mut impl Database, path: &Path, file_version: i64) -> Result<(), StoreError> {
    let first_step = UPGRADE_STEPS
        .iter()
        .position(|(from_version, _)| *from_version == file_version)
        .ok_or(StoreError::TooOldToUpgrade { file_version })?;
    database.run("PRAGMA wal_checkpoint(TRUNCATE)", &[])?;
    database.copy_file(&copy_path(path, file_version))?;
    database.set_pragma("foreign_keys", Value::Text("OFF".to_owned()))?;
    in_write_transaction(database, |database| {
        for (from_version, sql) in &UPGRADE_STEPS[first_step..] {
            database.run_batch(sql)?;
            database.set_pragma("user_version", Value::Integer(from_version + 1))?;
        }
        Ok(())
    })
}

fn copy_path(path: &Path, file_version: i64) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    path.with_file_name(format!("{stem}-version-{file_version}{extension}"))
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
        let _rollback_failure = database.run_batch("ROLLBACK");
    }
    result
}
