//! SQLite, on the storage thread.
//!
//! [`start_storage_thread`] starts the thread that owns the one connection to the library file and answers the
//! requests of `notebook-store` on it. This crate holds no statement of its own: every one comes from
//! `notebook-store` through its `Database` interface.

use std::path::Path;
use std::thread;

use notebook_store::{
    Database, DatabaseError, FileAccess, FilePart, PartWorkSender, Row, Storage, Value,
    storage_link_with_file_parts,
};
use rusqlite::types::Value as SqliteValue;
use rusqlite::{Connection, OpenFlags, ToSql};

/// Starts the storage thread and returns the caller's end of its link.
///
/// The thread ends when it is sent `StorageRequest::Close` or when the returned end is dropped.
///
/// # Errors
///
/// Returns an error when the operating system cannot start a thread.
pub fn start_storage_thread() -> std::io::Result<Storage> {
    start_storage_thread_with_file_parts(Vec::new()).map(|(storage, _part_work)| storage)
}

/// Starts the storage thread, which brings each of `file_parts` up to its version whenever it opens a library file,
/// and returns the caller's end of its link and the end that part work is sent through.
///
/// The thread ends when it is sent `StorageRequest::Close` or when both returned ends, and every copy of the second,
/// are dropped.
///
/// # Errors
///
/// Returns an error when the operating system cannot start a thread.
pub fn start_storage_thread_with_file_parts(
    file_parts: Vec<FilePart>,
) -> std::io::Result<(Storage, PartWorkSender)> {
    let (storage, server) = storage_link_with_file_parts(file_parts);
    let part_work = server.part_work_sender();
    thread::Builder::new()
        .name("storage".to_owned())
        .spawn(move || server.serve(SqliteDatabase::open))?;
    Ok((storage, part_work))
}

/// PROTOTYPE: storage on the calling thread, where a platform has no threads.
#[must_use]
pub fn storage_on_the_calling_thread() -> Storage {
    notebook_store::storage_on_the_calling_thread(SqliteDatabase::open)
}

const PREPARED_STATEMENTS_KEPT: usize = 256;

#[derive(Debug)]
struct SqliteDatabase(Connection);

impl SqliteDatabase {
    fn open(path: &Path, file_access: FileAccess) -> Result<Self, DatabaseError> {
        match file_access {
            FileAccess::ReadAndWrite => Connection::open(path),
            FileAccess::ReadOnly => Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ),
        }
        .map(|connection| {
            connection.set_prepared_statement_cache_capacity(PREPARED_STATEMENTS_KEPT);
            Self(connection)
        })
        .map_err(database_error)
    }
}

fn database_error(error: rusqlite::Error) -> DatabaseError {
    match error {
        rusqlite::Error::SqliteFailure(failure, Some(message))
            if failure.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            DatabaseError::table_rule_broken(message)
        }
        rusqlite::Error::SqliteFailure(_, Some(message)) => DatabaseError::new(message),
        other => DatabaseError::new(other.to_string()),
    }
}

fn to_sqlite(value: &Value) -> SqliteValue {
    match value {
        Value::Null => SqliteValue::Null,
        Value::Integer(number) => SqliteValue::Integer(*number),
        Value::Text(text) => SqliteValue::Text(text.clone()),
        Value::Bytes(bytes) => SqliteValue::Blob(bytes.clone()),
    }
}

fn from_sqlite(value: SqliteValue) -> Result<Value, DatabaseError> {
    match value {
        SqliteValue::Null => Ok(Value::Null),
        SqliteValue::Integer(number) => Ok(Value::Integer(number)),
        SqliteValue::Text(text) => Ok(Value::Text(text)),
        SqliteValue::Blob(bytes) => Ok(Value::Bytes(bytes)),
        SqliteValue::Real(_) => Err(DatabaseError::new("a column holds a real number")),
    }
}

impl Database for SqliteDatabase {
    fn run_batch(&mut self, sql: &str) -> Result<(), DatabaseError> {
        self.0.execute_batch(sql).map_err(database_error)
    }

    fn run(&mut self, sql: &str, values: &[(&str, Value)]) -> Result<Vec<Row>, DatabaseError> {
        let mut statement = self.0.prepare_cached(sql).map_err(database_error)?;
        let column_count = statement.column_count();
        let sqlite_values: Vec<SqliteValue> =
            values.iter().map(|(_, value)| to_sqlite(value)).collect();
        let named: Vec<(&str, &dyn ToSql)> = values
            .iter()
            .zip(&sqlite_values)
            .map(|((name, _), value)| (*name, value as &dyn ToSql))
            .collect();
        let mut rows = statement.query(named.as_slice()).map_err(database_error)?;
        let mut result = Vec::new();
        while let Some(row) = rows.next().map_err(database_error)? {
            let values = (0..column_count)
                .map(|column| {
                    row.get::<_, SqliteValue>(column)
                        .map_err(database_error)
                        .and_then(from_sqlite)
                })
                .collect::<Result<Row, _>>()?;
            result.push(values);
        }
        Ok(result)
    }

    fn read_pragma(&mut self, name: &str) -> Result<Value, DatabaseError> {
        let value: SqliteValue = self
            .0
            .pragma_query_value(None, name, |row| row.get(0))
            .map_err(database_error)?;
        from_sqlite(value)
    }

    fn set_pragma(&mut self, name: &str, value: Value) -> Result<(), DatabaseError> {
        self.0
            .pragma(None, name, to_sqlite(&value), |_| Ok(()))
            .map_err(database_error)
    }

    fn copy_file(&mut self, copy: &Path) -> Result<(), DatabaseError> {
        let path = self
            .0
            .path()
            .ok_or_else(|| DatabaseError::new("the database is not a file"))?;
        std::fs::copy(path, copy)
            .map(|_| ())
            .map_err(|error| DatabaseError::new(format!("the copy cannot be written: {error}")))
    }

    fn write_ahead_log_bytes(&self) -> Result<u64, DatabaseError> {
        let path = self
            .0
            .path()
            .ok_or_else(|| DatabaseError::new("the database is not a file"))?;
        let mut log_path = std::ffi::OsString::from(path);
        log_path.push("-wal");
        match std::fs::metadata(&log_path) {
            Ok(metadata) => Ok(metadata.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(DatabaseError::new(format!(
                "the size of the log cannot be read: {error}"
            ))),
        }
    }
}
