use notebook_model::{BlockId, Id, NoteId};
use notebook_store::{Content, ContentId, FilePart, PartTransaction, StoreError, Value};
use sync_protocol::{
    Cursor, DeviceId, Generation, LibraryId, Sequence, SessionToken, Timestamp, Version,
};

use crate::payloads::content_from_payload;

mod library_row;
mod record_rows;
mod stored_values;

pub use library_row::{JoinedLibrary, StoredSession, SyncLibraryRow};
use record_rows::agreed_from_row;
pub use record_rows::{Agreed, UnconfirmedRecord};
use stored_values::{bad_row, content_of_row, integer, kind_and_id, number, stored_number};

/// The engine's file part, `sync`: its library, what it and the server agreed on, and what it could not read.
///
/// This module holds every statement on the engine's own tables, and none that names a table of storage's: the engine
/// reaches notebooks, notes, blocks and the change queue through storage's own reads in part work.
pub const SYNC_FILE_PART: FilePart = FilePart {
    name: "sync",
    steps: &[VERSION_1, VERSION_2, VERSION_3, VERSION_4, VERSION_5],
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

const VERSION_3: &str = "
ALTER TABLE sync_records RENAME TO sync_records_of_version_2;

CREATE TABLE sync_records (
    record_kind INTEGER NOT NULL CHECK (record_kind BETWEEN 0 AND 3),
    id BLOB NOT NULL CHECK (length(id) = 16),
    version INTEGER,
    base BLOB NOT NULL,
    unconfirmed INTEGER NOT NULL DEFAULT 0 CHECK (unconfirmed IN (0, 1)),
    parent_id BLOB CHECK (parent_id IS NULL OR length(parent_id) = 16),
    PRIMARY KEY (record_kind, id)
) STRICT, WITHOUT ROWID;

INSERT INTO sync_records (record_kind, id, version, base, unconfirmed, parent_id)
SELECT record_kind, id, version, base, unconfirmed, parent_id FROM sync_records_of_version_2;

DROP TABLE sync_records_of_version_2;

CREATE INDEX sync_records_by_parent ON sync_records (record_kind, parent_id) WHERE parent_id IS NOT NULL;
";

const VERSION_4: &str = "
ALTER TABLE sync_records RENAME TO sync_records_of_version_3;

CREATE TABLE sync_records (
    record_kind INTEGER NOT NULL CHECK (record_kind BETWEEN 0 AND 4),
    id BLOB NOT NULL CHECK (length(id) = 16),
    version INTEGER,
    base BLOB NOT NULL,
    unconfirmed INTEGER NOT NULL DEFAULT 0 CHECK (unconfirmed IN (0, 1)),
    parent_id BLOB CHECK (parent_id IS NULL OR length(parent_id) = 16),
    PRIMARY KEY (record_kind, id)
) STRICT, WITHOUT ROWID;

INSERT INTO sync_records (record_kind, id, version, base, unconfirmed, parent_id)
SELECT record_kind, id, version, base, unconfirmed OR version IS NOT NULL, parent_id FROM sync_records_of_version_3;

UPDATE sync_library SET cursor_seq = 0, cursor_floor = 0;

DROP TABLE sync_records_of_version_3;

CREATE INDEX sync_records_by_parent ON sync_records (record_kind, parent_id) WHERE parent_id IS NOT NULL;
";

const VERSION_5: &str = "
ALTER TABLE sync_records ADD COLUMN never_held INTEGER NOT NULL DEFAULT 0 CHECK (never_held IN (0, 1));

UPDATE sync_records SET never_held = 1 WHERE version IS NULL;
";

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

/// Points the file at `joined`, with a pull cursor of 0, and forgets every version while keeping every base, each
/// record marked as one `joined` never held until a pull or a push shows that it does.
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
        "UPDATE sync_records SET version = NULL, unconfirmed = 0, never_held = 1",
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
        seq: number(integer(&row[1], "sync_library")?, Sequence::new)?,
        floor: number(integer(&row[2], "sync_library")?, Sequence::new)?,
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

/// Marks each of `records` as seen by a pull from the start, the first after joining too: the server holds it.
pub fn confirm_records(
    transaction: &mut PartTransaction<'_>,
    records: &[ContentId],
) -> Result<(), StoreError> {
    for record in records {
        let (kind, id) = kind_and_id(*record);
        transaction.database().run(
            "UPDATE sync_records SET unconfirmed = 0, never_held = 0 \
             WHERE record_kind = :kind AND id = :id AND (unconfirmed = 1 OR never_held = 1)",
            &[(":kind", Value::Integer(kind)), (":id", id)],
        )?;
    }
    Ok(())
}

/// Up to `count` records still unconfirmed, after `after` in their order: notes first, then blocks, then the
/// library's settings, then its ignored words, then notebooks, each kind by id.
///
/// A note kept from its deletion is then no longer agreed when its blocks are applied.
pub fn read_unconfirmed(
    transaction: &mut PartTransaction<'_>,
    after: Option<ContentId>,
    count: u32,
) -> Result<Vec<UnconfirmedRecord>, StoreError> {
    let (after_kind, after_id) = after.map_or((Value::Null, Value::Null), |after| {
        let (kind, id) = kind_and_id(after);
        (Value::Integer(kind), id)
    });
    let place = place_among_unconfirmed("record_kind");
    let after_place = place_among_unconfirmed(":kind");
    let rows = transaction.database().run(
        &format!(
            "SELECT record_kind, id, never_held FROM sync_records WHERE unconfirmed = 1 \
             AND (:kind IS NULL OR ({place}, id) > ({after_place}, :id)) \
             ORDER BY {place}, id LIMIT :count"
        ),
        &[
            (":kind", after_kind),
            (":id", after_id),
            (":count", Value::Integer(i64::from(count))),
        ],
    )?;
    rows.iter()
        .map(|row| {
            Ok(UnconfirmedRecord {
                id: content_of_row(&row[0], &row[1])?,
                never_held: integer(&row[2], "sync_records")? == 1,
            })
        })
        .collect()
}

fn place_among_unconfirmed(record_kind: &str) -> String {
    format!("({record_kind} + 4) % 5")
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

/// Stores what this device and the server agreed on for `content`, which the library then held.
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
         parent_id = excluded.parent_id, unconfirmed = 0, never_held = 0",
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
        Content::Notebook(_) | Content::LibrarySettings(_) | Content::IgnoredWords(_) => None,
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
    let child: fn(Id) -> ContentId = match parent {
        ContentId::Notebook(_) => |id| ContentId::Note(NoteId::new(id)),
        ContentId::Note(_) => |id| ContentId::Block(BlockId::new(id)),
        ContentId::Block(_) | ContentId::LibrarySettings | ContentId::IgnoredWords => {
            return Ok(Vec::new());
        }
    };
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
            let id = Id::from_bytes(
                id.as_slice()
                    .try_into()
                    .map_err(|_wrong_length| bad_row("a record's id is not 16 bytes"))?,
            );
            Ok((child(id), agreed_from_row(&row[1], &row[2])?))
        })
        .collect()
}

/// Sets the version this device holds for `content`, keeping its base, or forgets it.
///
/// A record with nothing agreed gains a row with an empty base, which no payload equals, so that it is sent against
/// the version. A version shows that the library held the record; a row made with none, as for a record queued beside
/// a tombstone, is marked as one the library never held.
pub fn write_version(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    version: Option<Version>,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base, never_held) \
         VALUES (:kind, :id, :version, x'', :version IS NULL) \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version, \
         never_held = never_held AND excluded.version IS NULL",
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
/// so that the record is sent against the tombstone's version and brought back under its name. The library held it.
pub fn write_tombstone_version(
    transaction: &mut PartTransaction<'_>,
    content: ContentId,
    version: Version,
) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    transaction.database().run(
        "INSERT INTO sync_records (record_kind, id, version, base) VALUES (:kind, :id, :version, x'') \
         ON CONFLICT (record_kind, id) DO UPDATE SET version = excluded.version, base = x'', never_held = 0",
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

/// How many records this device and the server agreed on.
pub fn count_agreed(transaction: &mut PartTransaction<'_>) -> Result<u64, StoreError> {
    let rows = transaction
        .database()
        .run("SELECT count(*) FROM sync_records", &[])?;
    number(
        integer(
            rows.first()
                .and_then(|row| row.first())
                .unwrap_or(&Value::Null),
            "sync_records",
        )?,
        Some,
    )
}
