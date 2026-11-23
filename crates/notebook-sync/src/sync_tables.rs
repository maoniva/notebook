use notebook_store::{ContentId, FilePart, PartTransaction, StoreError, Value};
use sync_protocol::{Cursor, Generation, Sequence, Version};

/// The engine's file part, `sync`: its library, what it and the server agreed on, and what it could not read.
///
/// This module holds every statement on the engine's own tables, and none that names a table of storage's: the engine
/// reaches notebooks, notes, blocks and the change queue through storage's own reads in part work.
pub const SYNC_FILE_PART: FilePart = FilePart {
    name: "sync",
    steps: &[VERSION_1],
};

const VERSION_1: &str = "
CREATE TABLE sync_library (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    library_id BLOB CHECK (library_id IS NULL OR length(library_id) = 16),
    device_id TEXT,
    generation INTEGER,
    cursor_seq INTEGER NOT NULL DEFAULT 0,
    cursor_floor INTEGER NOT NULL DEFAULT 0,
    session_token TEXT,
    session_expires INTEGER,
    left_library_id BLOB CHECK (left_library_id IS NULL OR length(left_library_id) = 16)
) STRICT;

INSERT INTO sync_library (only_row) VALUES (1);

CREATE TABLE sync_records (
    record_kind INTEGER NOT NULL CHECK (record_kind BETWEEN 0 AND 2),
    id BLOB NOT NULL CHECK (length(id) = 16),
    version INTEGER,
    base BLOB NOT NULL,
    unconfirmed INTEGER NOT NULL DEFAULT 0 CHECK (unconfirmed IN (0, 1)),
    PRIMARY KEY (record_kind, id)
) STRICT, WITHOUT ROWID;

CREATE TABLE sync_held (
    name TEXT PRIMARY KEY,
    version INTEGER NOT NULL,
    reason INTEGER NOT NULL CHECK (reason BETWEEN 1 AND 3),
    tried INTEGER NOT NULL
) STRICT;
";

/// What this device and the server last agreed on for one record: the server's version, and the payload as the
/// base of the next merge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreed {
    /// The server's version, or `None` when the bytes are kept and the version is not.
    pub version: Option<Version>,
    /// The payload last agreed.
    pub base: Vec<u8>,
}

/// The stored pull cursor, or `None` before the first page is applied.
pub fn read_cursor(transaction: &mut PartTransaction<'_>) -> Result<Option<Cursor>, StoreError> {
    let rows = transaction.database().run(
        "SELECT generation, cursor_seq, cursor_floor FROM sync_library",
        &[],
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let Value::Integer(generation) = row[0] else {
        return Ok(None);
    };
    Ok(Some(Cursor {
        generation: number(generation, Generation::new)?,
        seq: number(integer(&row[1])?, Sequence::new)?,
        floor: number(integer(&row[2])?, Sequence::new)?,
    }))
}

/// Stores the pull cursor.
pub fn write_cursor(
    transaction: &mut PartTransaction<'_>,
    cursor: Cursor,
) -> Result<(), StoreError> {
    transaction.database().run(
        "UPDATE sync_library SET generation = :generation, cursor_seq = :seq, cursor_floor = :floor",
        &[
            (":generation", stored_number(cursor.generation.get())),
            (":seq", stored_number(cursor.seq.get())),
            (":floor", stored_number(cursor.floor.get())),
        ],
    )?;
    Ok(())
}

/// What this device and the server last agreed on for `content`, if anything.
pub fn read_agreed(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
) -> Result<Option<Agreed>, StoreError> {
    let (kind, id) = kind_and_id(content);
    let rows = transaction.database().run(
        "SELECT version, base FROM sync_records WHERE record_kind = :kind AND id = :id",
        &[(":kind", Value::Integer(kind)), (":id", id)],
    )?;
    rows.first()
        .map(|row| {
            let version = match row[0] {
                Value::Integer(version) => Some(number(version, Version::new)?),
                _ => None,
            };
            let Value::Bytes(base) = &row[1] else {
                return Err(bad_row("a record's base is not bytes"));
            };
            Ok(Agreed {
                version,
                base: base.clone(),
            })
        })
        .transpose()
}

/// Stores what this device and the server agreed on for `content`.
pub fn write_agreed(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    agreed: &Agreed,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base) VALUES (:kind, :id, :version, :base) \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version, base = excluded.base, unconfirmed = 0",
        &[
            (":kind", Value::Integer(kind)),
            (":id", id),
            (":version", agreed.version.map_or(Value::Null, |version| stored_number(version.get()))),
            (":base", Value::Bytes(agreed.base.clone())),
        ],
    )?;
    Ok(())
}

/// Sets the version this device holds for `content`, keeping its base, or forgets it.
pub fn write_version(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    version: Option<Version>,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "UPDATE sync_records SET version = :version WHERE record_kind = :kind AND id = :id",
        &[
            (":kind", Value::Integer(kind)),
            (":id", id),
            (
                ":version",
                version.map_or(Value::Null, |version| stored_number(version.get())),
            ),
        ],
    )?;
    Ok(())
}

/// Forgets what this device and the server agreed on for `content`, once the record is gone from both.
pub fn forget_agreed(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "DELETE FROM sync_records WHERE record_kind = :kind AND id = :id",
        &[(":kind", Value::Integer(kind)), (":id", id)],
    )?;
    Ok(())
}

fn kind_and_id(content: ContentId) -> (i64, Value) {
    match content {
        ContentId::Notebook(notebook) => (0, Value::Bytes(notebook.id().to_bytes().to_vec())),
        ContentId::Note(note) => (1, Value::Bytes(note.id().to_bytes().to_vec())),
        ContentId::Block(block) => (2, Value::Bytes(block.id().to_bytes().to_vec())),
    }
}

fn integer(value: &Value) -> Result<i64, StoreError> {
    match value {
        Value::Integer(number) => Ok(*number),
        _ => Err(bad_row("a number of sync_library is not an integer")),
    }
}

fn number<T>(stored: i64, new: impl Fn(u64) -> Option<T>) -> Result<T, StoreError> {
    u64::try_from(stored)
        .ok()
        .and_then(new)
        .ok_or_else(|| bad_row(format!("the number {stored} is out of its range")))
}

fn stored_number(number: u64) -> Value {
    Value::Integer(i64::try_from(number).unwrap_or(i64::MAX))
}

fn bad_row(reason: impl Into<String>) -> StoreError {
    StoreError::BadRow(reason.into())
}
