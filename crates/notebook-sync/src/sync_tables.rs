use notebook_store::{Content, ContentId, FilePart, PartTransaction, StoreError, Value};
use sync_protocol::{
    Cursor, DeviceId, Generation, LibraryId, Sequence, SessionToken, Timestamp, Version,
};

use crate::payloads::content_from_payload;

/// The engine's file part, `sync`: its library, what it and the server agreed on, and what it could not read.
///
/// This module holds every statement on the engine's own tables, and none that names a table of storage's: the engine
/// reaches notebooks, notes, blocks and the change queue through storage's own reads in part work.
pub const SYNC_FILE_PART: FilePart = FilePart {
    name: "sync",
    steps: &[VERSION_1, VERSION_2],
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

const VERSION_2: &str = "
ALTER TABLE sync_records ADD COLUMN parent_id BLOB CHECK (parent_id IS NULL OR length(parent_id) = 16);

CREATE INDEX sync_records_by_parent ON sync_records (record_kind, parent_id) WHERE parent_id IS NOT NULL;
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

/// The row of `sync_library`: which library the file syncs with, as which device, its session, and a younger library
/// it left and has not finished leaving.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncLibraryRow {
    /// The library the file belongs to, or `None` before the device has one.
    pub library: Option<LibraryId>,
    /// The device the file last synced as.
    pub device: Option<DeviceId>,
    /// The session kept from the last sign-in.
    pub session: Option<StoredSession>,
    /// A younger library the device left while joining the oldest, until the server deleted it and its key is gone.
    pub left_library: Option<LibraryId>,
}

/// A session's token and when it expires, as the file keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredSession {
    /// The token.
    pub token: SessionToken,
    /// When it expires.
    pub expires: Timestamp,
}

/// The library a file is pointed at when its device joins one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinedLibrary {
    /// The library.
    pub library: LibraryId,
    /// The device that joined it.
    pub device: DeviceId,
    /// The library's generation.
    pub generation: Generation,
    /// The session the device signed in with.
    pub session: StoredSession,
    /// The younger library the device leaves, if it was on one.
    pub left_library: Option<LibraryId>,
}

/// The row of `sync_library`.
pub fn read_sync_library(
    transaction: &mut PartTransaction<'_>,
) -> Result<SyncLibraryRow, StoreError> {
    let rows = transaction.database().run(
        "SELECT library_id, device_id, session_token, session_expires, left_library_id FROM sync_library",
        &[],
    )?;
    let Some(row) = rows.first() else {
        return Ok(SyncLibraryRow::default());
    };
    let library_id = |value: &Value| match value {
        Value::Bytes(bytes) => <[u8; 16]>::try_from(bytes.as_slice())
            .map(LibraryId::new)
            .map(Some)
            .map_err(|_wrong_length| bad_row("a library id of sync_library is not 16 bytes")),
        _ => Ok(None),
    };
    let text = |value: &Value| match value {
        Value::Text(text) => Some(text.clone()),
        _ => None,
    };
    let session = match (text(&row[2]), &row[3]) {
        (Some(token), Value::Integer(expires)) => Some(StoredSession {
            token: SessionToken::parse(&token)
                .ok_or_else(|| bad_row("a session token does not read"))?,
            expires: number(*expires, Timestamp::new)?,
        }),
        _ => None,
    };
    Ok(SyncLibraryRow {
        library: library_id(&row[0])?,
        device: text(&row[1]).and_then(|device| DeviceId::parse(&device)),
        session,
        left_library: library_id(&row[4])?,
    })
}

/// Points the file at `joined`, with a pull cursor of 0, and forgets every version while keeping every base.
pub fn point_at_library(
    transaction: &mut PartTransaction<'_>,
    joined: &JoinedLibrary,
) -> Result<(), StoreError> {
    transaction.database().run(
        "UPDATE sync_library SET library_id = :library, device_id = :device, generation = :generation, \
         cursor_seq = 0, cursor_floor = 0, session_token = :token, session_expires = :expires, \
         left_library_id = :left",
        &[
            (":library", Value::Bytes(joined.library.bytes().to_vec())),
            (":device", Value::Text(joined.device.to_text())),
            (":generation", stored_number(joined.generation.get())),
            (":token", Value::Text(joined.session.token.to_text())),
            (":expires", stored_number(joined.session.expires.get())),
            (
                ":left",
                joined
                    .left_library
                    .map_or(Value::Null, |left| Value::Bytes(left.bytes().to_vec())),
            ),
        ],
    )?;
    transaction.database().run(
        "UPDATE sync_records SET version = NULL, unconfirmed = 0",
        &[],
    )?;
    Ok(())
}

/// Keeps the session the device signed in with.
pub fn write_session(
    transaction: &mut PartTransaction<'_>,
    session: StoredSession,
) -> Result<(), StoreError> {
    transaction.database().run(
        "UPDATE sync_library SET session_token = :token, session_expires = :expires",
        &[
            (":token", Value::Text(session.token.to_text())),
            (":expires", stored_number(session.expires.get())),
        ],
    )?;
    Ok(())
}

/// Forgets the younger library the device left, once it is deleted and its key is gone.
pub fn forget_left_library(transaction: &mut PartTransaction<'_>) -> Result<(), StoreError> {
    transaction
        .database()
        .run("UPDATE sync_library SET left_library_id = NULL", &[])?;
    Ok(())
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

/// Sets the pull cursor to the start of `generation` and every record agreed unconfirmed, forgetting every version
/// while keeping every base when `forget_versions` says so, for a pull from the start that confirms each record it
/// sees.
pub fn start_pull_from_start(
    transaction: &mut PartTransaction<'_>,
    generation: Generation,
    forget_versions: bool,
) -> Result<(), StoreError> {
    transaction.database().run(
        "UPDATE sync_library SET generation = :generation, cursor_seq = 0, cursor_floor = 0",
        &[(":generation", stored_number(generation.get()))],
    )?;
    let statement = if forget_versions {
        "UPDATE sync_records SET unconfirmed = 1, version = NULL"
    } else {
        "UPDATE sync_records SET unconfirmed = 1"
    };
    transaction.database().run(statement, &[])?;
    Ok(())
}

/// Marks each of `records` as seen by a pull from the start: the server holds it.
pub fn confirm_records(
    transaction: &mut PartTransaction<'_>,
    records: &[ContentId],
) -> Result<(), StoreError> {
    for record in records {
        let (kind, id) = kind_and_id(*record);
        transaction.database().run(
            "UPDATE sync_records SET unconfirmed = 0 WHERE record_kind = :kind AND id = :id AND unconfirmed = 1",
            &[(":kind", Value::Integer(kind)), (":id", id)],
        )?;
    }
    Ok(())
}

/// Up to `count` records still unconfirmed, after `after` in their order: notes first, then blocks, then notebooks,
/// each kind by id, so that a note kept from its deletion is no longer agreed when its blocks are applied.
pub fn read_unconfirmed(
    transaction: &mut PartTransaction<'_>,
    after: Option<ContentId>,
    count: u32,
) -> Result<Vec<ContentId>, StoreError> {
    let (after_place, after_id) = after.map_or((-1, Value::Bytes(Vec::new())), |after| {
        let (kind, id) = kind_and_id(after);
        ((kind + 2) % 3, id)
    });
    let rows = transaction.database().run(
        "SELECT record_kind, id FROM sync_records WHERE unconfirmed = 1 \
         AND ((record_kind + 2) % 3 > :place OR ((record_kind + 2) % 3 = :place AND id > :id)) \
         ORDER BY (record_kind + 2) % 3, id LIMIT :count",
        &[
            (":place", Value::Integer(after_place)),
            (":id", after_id),
            (":count", Value::Integer(i64::from(count))),
        ],
    )?;
    rows.iter()
        .map(|row| content_of_row(&row[0], &row[1]))
        .collect()
}

fn content_of_row(kind: &Value, id: &Value) -> Result<ContentId, StoreError> {
    let Value::Bytes(id) = id else {
        return Err(bad_row("a record's id is not bytes"));
    };
    let id = notebook_model::Id::from_bytes(
        id.as_slice()
            .try_into()
            .map_err(|_wrong_length| bad_row("a record's id is not 16 bytes"))?,
    );
    match kind {
        Value::Integer(0) => Ok(ContentId::Notebook(notebook_model::NotebookId::new(id))),
        Value::Integer(1) => Ok(ContentId::Note(notebook_model::NoteId::new(id))),
        Value::Integer(2) => Ok(ContentId::Block(notebook_model::BlockId::new(id))),
        _ => Err(bad_row("a record's kind is not 0, 1 or 2")),
    }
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
        .map(|row| agreed_from_row(&row[0], &row[1]))
        .transpose()
}

fn agreed_from_row(version: &Value, base: &Value) -> Result<Agreed, StoreError> {
    let version = match *version {
        Value::Integer(version) => Some(number(version, Version::new)?),
        _ => None,
    };
    let Value::Bytes(base) = base else {
        return Err(bad_row("a record's base is not bytes"));
    };
    Ok(Agreed {
        version,
        base: base.clone(),
    })
}

/// Stores what this device and the server agreed on for `content`.
pub fn write_agreed(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    agreed: &Agreed,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    let parent = content_from_payload(content, &agreed.base)
        .ok()
        .and_then(|content| parent_of(&content))
        .map_or(Value::Null, |parent| kind_and_id(parent).1);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base, parent_id) \
         VALUES (:kind, :id, :version, :base, :parent) \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version, base = excluded.base, \
         parent_id = excluded.parent_id, unconfirmed = 0",
        &[
            (":kind", Value::Integer(kind)),
            (":id", id),
            (":version", agreed.version.map_or(Value::Null, |version| stored_number(version.get()))),
            (":base", Value::Bytes(agreed.base.clone())),
            (":parent", parent),
        ],
    )?;
    Ok(())
}

/// The note a block belongs to, or the notebook a note does.
pub const fn parent_of(content: &Content) -> Option<ContentId> {
    match content {
        Content::Notebook(_) => None,
        Content::Note(note) => Some(ContentId::Notebook(note.notebook)),
        Content::Block(note_block) => Some(ContentId::Note(note_block.note)),
    }
}

/// Every record agreed whose base belongs to `parent`: the blocks of a note or the notes of a notebook, by id, after
/// `after` when it is given, at most `count`.
pub fn read_agreed_children(
    transaction: &mut PartTransaction<'_>,
    parent: ContentId,
    after: Option<ContentId>,
    count: u32,
) -> Result<Vec<(ContentId, Agreed)>, StoreError> {
    let (parent_kind, parent_id) = kind_and_id(parent);
    let after = after.map_or(Value::Null, |after| kind_and_id(after).1);
    let rows = transaction.database().run(
        "SELECT id, version, base FROM sync_records \
         WHERE record_kind = :kind AND parent_id = :parent AND (:after IS NULL OR id > :after) \
         ORDER BY id LIMIT :count",
        &[
            (":kind", Value::Integer(parent_kind + 1)),
            (":parent", parent_id),
            (":after", after),
            (":count", Value::Integer(i64::from(count))),
        ],
    )?;
    rows.iter()
        .map(|row| {
            let Value::Bytes(id) = &row[0] else {
                return Err(bad_row("a record's id is not bytes"));
            };
            let id = notebook_model::Id::from_bytes(
                id.as_slice()
                    .try_into()
                    .map_err(|_wrong_length| bad_row("a record's id is not 16 bytes"))?,
            );
            let child = match parent {
                ContentId::Notebook(_) => ContentId::Note(notebook_model::NoteId::new(id)),
                ContentId::Note(_) | ContentId::Block(_) => {
                    ContentId::Block(notebook_model::BlockId::new(id))
                }
            };
            Ok((child, agreed_from_row(&row[1], &row[2])?))
        })
        .collect()
}

/// Sets the version this device holds for `content`, keeping its base, or forgets it. A record with nothing agreed
/// gains the version with an empty base, which no payload equals, so that it is sent against the version.
pub fn write_version(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    version: Option<Version>,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base) VALUES (:kind, :id, :version, x'') \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version",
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

/// Sets the version of a tombstone the server answered for `content`, with an empty base, which no payload equals,
/// so that the record is sent against the tombstone's version and brought back under its name.
pub fn write_tombstone_version(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    version: Version,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base) VALUES (:kind, :id, :version, x'') \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version, base = x''",
        &[
            (":kind", Value::Integer(kind)),
            (":id", id),
            (":version", stored_number(version.get())),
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
