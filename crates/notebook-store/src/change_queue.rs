use notebook_model::{
    Block, BlockId, Id, IgnoredWords, NoteBlock, NoteId, NotebookId, OrderKey, SettingsHolder,
    SyncedSettings, Time,
};

use crate::database::{Database, Row, Value};
use crate::error::StoreError;
use crate::ignored_words::read_ignored_words;
use crate::requests::{NoteToPut, NotebookToPut};
use crate::rows::{
    BLOCK_COLUMNS, bad_row, block_from_row, bytes, id, id_value, integer, number_value,
    optional_integer, text, time,
};
use crate::settings::read_synced_settings;

/// The number the change queue gives each change, raised by every change to a notebook, note or block, to a synced
/// setting or to the ignored words, and never given twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChangeNumber(pub i64);

/// What syncs as one: a notebook, note or block, named by its id, or the library's settings or ignored words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentId {
    /// A notebook.
    Notebook(NotebookId),
    /// A note.
    Note(NoteId),
    /// A block.
    Block(BlockId),
    /// The library's settings, of which there is one.
    LibrarySettings,
    /// The library's ignored words, all of them as one.
    IgnoredWords,
}

impl ContentId {
    /// The id, 16 zero bytes for the library's settings and for its ignored words, of which every library has one.
    #[must_use]
    pub const fn id(self) -> Id {
        match self {
            Self::Notebook(notebook) => notebook.id(),
            Self::Note(note) => note.id(),
            Self::Block(block) => block.id(),
            Self::LibrarySettings | Self::IgnoredWords => Id::from_bytes([0; 16]),
        }
    }
}

/// A notebook as it syncs: its own row, and its synced settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncedNotebook {
    /// The notebook.
    pub notebook: NotebookToPut,
    /// Its synced values, none for a notebook that holds no value of its own.
    pub settings: SyncedSettings,
}

/// A notebook, note or block, or the library's settings or ignored words, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// A notebook, with its synced settings.
    Notebook(SyncedNotebook),
    /// A note, without its blocks.
    Note(NoteToPut),
    /// A block, with the note it is in.
    Block(NoteBlock),
    /// The library's synced settings.
    LibrarySettings(SyncedSettings),
    /// The library's ignored words.
    IgnoredWords(IgnoredWords),
}

/// What the library file holds of one notebook, note or block, or of the library's settings or ignored words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredContent {
    /// The notebook, note or block, or `None` when the file holds none of that id; the library's settings, or `None`
    /// when it holds no synced value; or its ignored words, or `None` when it holds none.
    pub content: Option<Content>,
    /// Its change number when the change queue holds it, or `None` when every change to it is settled.
    pub change_number: Option<ChangeNumber>,
}

/// One row of the change queue: a notebook, note or block, or the library's settings or ignored words, changed on this
/// device and not yet settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedChange {
    /// What changed.
    pub id: ContentId,
    /// The number of its latest change.
    pub change_number: ChangeNumber,
    /// It as stored now, or `None` when it was removed.
    pub content: Option<Content>,
}

const NOTEBOOK_KIND: i64 = 0;
const NOTE_KIND: i64 = 1;
const BLOCK_KIND: i64 = 2;
const LIBRARY_SETTINGS_KIND: i64 = 3;
const IGNORED_WORDS_KIND: i64 = 4;

pub fn kind_and_id(content: ContentId) -> (i64, Value) {
    let kind = match content {
        ContentId::Notebook(_) => NOTEBOOK_KIND,
        ContentId::Note(_) => NOTE_KIND,
        ContentId::Block(_) => BLOCK_KIND,
        ContentId::LibrarySettings => LIBRARY_SETTINGS_KIND,
        ContentId::IgnoredWords => IGNORED_WORDS_KIND,
    };
    (kind, id_value(content.id()))
}

fn content_id(row: &Row, kind_column: usize) -> Result<ContentId, StoreError> {
    let named = id(row, kind_column + 1)?;
    match integer(row, kind_column)? {
        NOTEBOOK_KIND => Ok(ContentId::Notebook(NotebookId::new(named))),
        NOTE_KIND => Ok(ContentId::Note(NoteId::new(named))),
        BLOCK_KIND => Ok(ContentId::Block(BlockId::new(named))),
        LIBRARY_SETTINGS_KIND => Ok(ContentId::LibrarySettings),
        IGNORED_WORDS_KIND => Ok(ContentId::IgnoredWords),
        other => Err(bad_row(format!(
            "the change queue holds content kind {other}"
        ))),
    }
}

/// The change number of `content` in the change queue, or `None` when it is not queued.
pub fn change_number_of(
    database: &mut impl Database,
    content: ContentId,
) -> Result<Option<ChangeNumber>, StoreError> {
    let (kind, id) = kind_and_id(content);
    let rows = database.run(
        "SELECT change_number FROM unsynced_changes WHERE content_kind = :kind AND id = :id",
        &[(":kind", Value::Integer(kind)), (":id", id)],
    )?;
    rows.first()
        .map(|row| Ok(ChangeNumber(integer(row, 0)?)))
        .transpose()
}

/// Takes `content` out of the change queue, whatever its number.
pub fn forget_change(database: &mut impl Database, content: ContentId) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    database.run(
        "DELETE FROM unsynced_changes WHERE content_kind = :kind AND id = :id",
        &[(":kind", Value::Integer(kind)), (":id", id)],
    )?;
    Ok(())
}

/// Puts `content` in the change queue with a new change number, unless the queue holds it already.
pub fn queue_change(database: &mut impl Database, content: ContentId) -> Result<(), StoreError> {
    let (kind, id) = kind_and_id(content);
    let queued = database.run(
        "INSERT INTO unsynced_changes (content_kind, id, change_number) \
         SELECT :kind, :id, next_change_number FROM unsynced_change_numbers WHERE true \
         ON CONFLICT (content_kind, id) DO NOTHING RETURNING id",
        &[(":kind", Value::Integer(kind)), (":id", id)],
    )?;
    if !queued.is_empty() {
        database.run(
            "UPDATE unsynced_change_numbers SET next_change_number = next_change_number + 1",
            &[],
        )?;
    }
    Ok(())
}

/// What `content` names as stored, with its change number.
pub fn read_content(
    database: &mut impl Database,
    content: ContentId,
) -> Result<StoredContent, StoreError> {
    let change_number = change_number_of(database, content)?;
    Ok(StoredContent {
        content: read_stored(database, content)?,
        change_number,
    })
}

fn read_stored(
    database: &mut impl Database,
    content: ContentId,
) -> Result<Option<Content>, StoreError> {
    match content {
        ContentId::Notebook(notebook) => read_notebook(database, notebook),
        ContentId::Note(note) => read_note(database, note),
        ContentId::Block(block) => read_block(database, block),
        ContentId::LibrarySettings => {
            let settings = read_synced_settings(database, SettingsHolder::Library)?;
            Ok((!settings.entries().is_empty()).then_some(Content::LibrarySettings(settings)))
        }
        ContentId::IgnoredWords => {
            let ignored = read_ignored_words(database)?;
            Ok((!ignored.is_empty()).then_some(Content::IgnoredWords(ignored)))
        }
    }
}

fn read_notebook(
    database: &mut impl Database,
    notebook: NotebookId,
) -> Result<Option<Content>, StoreError> {
    let rows = database.run(
        "SELECT name, created FROM notebooks WHERE id = :id",
        &[(":id", id_value(notebook.id()))],
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let notebook = NotebookToPut {
        id: notebook,
        name: text(row, 0)?.to_owned(),
        created: time(row, 1)?,
    };
    with_settings(database, notebook).map(|notebook| Some(Content::Notebook(notebook)))
}

fn with_settings(
    database: &mut impl Database,
    notebook: NotebookToPut,
) -> Result<SyncedNotebook, StoreError> {
    let settings = read_synced_settings(database, SettingsHolder::Notebook(notebook.id))?;
    Ok(SyncedNotebook { notebook, settings })
}

fn read_note(database: &mut impl Database, note: NoteId) -> Result<Option<Content>, StoreError> {
    let rows = database.run(
        "SELECT b.id, n.created, n.modified, n.written, n.deleted \
         FROM notes AS n JOIN notebooks AS b ON b.notebook_row = n.notebook_row WHERE n.id = :id",
        &[(":id", id_value(note.id()))],
    )?;
    rows.first()
        .map(|row| {
            Ok(Content::Note(NoteToPut {
                id: note,
                notebook: NotebookId::new(id(row, 0)?),
                created: time(row, 1)?,
                modified: time(row, 2)?,
                written: optional_integer(row, 3)?
                    .map(|day| {
                        i32::try_from(day).map_err(|_out_of_range| {
                            bad_row(format!("the written day {day} is out of range"))
                        })
                    })
                    .transpose()?,
                deleted: optional_integer(row, 4)?.map(Time::from_unix_millis),
            }))
        })
        .transpose()
}

fn read_block(database: &mut impl Database, block: BlockId) -> Result<Option<Content>, StoreError> {
    let rows = database.run(
        &format!(
            "SELECT n.id, {} FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row WHERE b.id = :id",
            block_columns_of("b")
        ),
        &[(":id", id_value(block.id()))],
    )?;
    rows.first()
        .map(|row| {
            Ok(Content::Block(NoteBlock {
                note: NoteId::new(id(row, 0)?),
                block: block_from_row(row, 1)?,
            }))
        })
        .transpose()
}

fn block_columns_of(table: &str) -> String {
    BLOCK_COLUMNS
        .split(", ")
        .map(|column| format!("{table}.{column}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every block of `note`, in order.
pub fn read_note_blocks(
    database: &mut impl Database,
    note: NoteId,
) -> Result<Vec<Block>, StoreError> {
    let rows = database.run(
        &format!(
            "SELECT {} FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row \
             WHERE n.id = :note_id ORDER BY b.order_key",
            block_columns_of("b")
        ),
        &[(":note_id", id_value(note.id()))],
    )?;
    rows.iter().map(|row| block_from_row(row, 0)).collect()
}

/// The block of `note` that holds `order_key`, if one does.
pub fn read_block_at_order_key(
    database: &mut impl Database,
    note: NoteId,
    order_key: &OrderKey,
) -> Result<Option<Block>, StoreError> {
    let rows = database.run(
        &format!(
            "SELECT {} FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row \
             WHERE n.id = :note_id AND b.order_key = :order_key",
            block_columns_of("b")
        ),
        &[
            (":note_id", id_value(note.id())),
            (":order_key", Value::Bytes(order_key.as_bytes().to_vec())),
        ],
    )?;
    rows.first().map(|row| block_from_row(row, 0)).transpose()
}

/// The order key of the block of `note` that comes right after `order_key`, if one does.
pub fn read_order_key_after(
    database: &mut impl Database,
    note: NoteId,
    order_key: &OrderKey,
) -> Result<Option<OrderKey>, StoreError> {
    let rows = database.run(
        "SELECT b.order_key FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row \
         WHERE n.id = :note_id AND b.order_key > :order_key ORDER BY b.order_key LIMIT 1",
        &[
            (":note_id", id_value(note.id())),
            (":order_key", Value::Bytes(order_key.as_bytes().to_vec())),
        ],
    )?;
    rows.first()
        .map(|row| {
            OrderKey::from_bytes(bytes(row, 0)?.to_vec())
                .map_err(|problem| bad_row(format!("an order key: {problem}")))
        })
        .transpose()
}

/// Whether `notebook` holds any note, in Recently Deleted or not.
pub fn notebook_holds_notes(
    database: &mut impl Database,
    notebook: NotebookId,
) -> Result<bool, StoreError> {
    let rows = database.run(
        "SELECT 1 FROM notes AS n JOIN notebooks AS b ON b.notebook_row = n.notebook_row \
         WHERE b.id = :id LIMIT 1",
        &[(":id", id_value(notebook.id()))],
    )?;
    Ok(!rows.is_empty())
}

/// Up to `count` of the blocks of `note`, by id.
pub fn block_ids_of_note(
    database: &mut impl Database,
    note: NoteId,
    count: u32,
) -> Result<Vec<BlockId>, StoreError> {
    let rows = database.run(
        "SELECT b.id FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row \
         WHERE n.id = :id ORDER BY b.id LIMIT :count",
        &[
            (":id", id_value(note.id())),
            (":count", Value::Integer(i64::from(count))),
        ],
    )?;
    rows.iter()
        .map(|row| Ok(BlockId::new(id(row, 0)?)))
        .collect()
}

/// Every notebook, by id, each with its synced settings.
pub fn read_notebooks(database: &mut impl Database) -> Result<Vec<SyncedNotebook>, StoreError> {
    let rows = database.run("SELECT id, name, created FROM notebooks ORDER BY id", &[])?;
    rows.iter()
        .map(|row| {
            let notebook = NotebookToPut {
                id: NotebookId::new(id(row, 0)?),
                name: text(row, 1)?.to_owned(),
                created: time(row, 2)?,
            };
            with_settings(database, notebook)
        })
        .collect()
}

/// Every note of `notebook`, in Recently Deleted or not, by id.
pub fn read_notebook_notes(
    database: &mut impl Database,
    notebook: NotebookId,
) -> Result<Vec<NoteId>, StoreError> {
    let rows = database.run(
        "SELECT n.id FROM notes AS n JOIN notebooks AS b ON b.notebook_row = n.notebook_row \
         WHERE b.id = :notebook_id ORDER BY n.id",
        &[(":notebook_id", id_value(notebook.id()))],
    )?;
    rows.iter()
        .map(|row| Ok(NoteId::new(id(row, 0)?)))
        .collect()
}

/// Up to `count` rows of the change queue whose number is after `after`, oldest first, each with what it names as
/// stored now.
pub fn read_change_queue(
    database: &mut impl Database,
    after: ChangeNumber,
    count: u32,
) -> Result<Vec<QueuedChange>, StoreError> {
    let rows = database.run(
        "SELECT content_kind, id, change_number FROM unsynced_changes \
         WHERE change_number > :after ORDER BY change_number LIMIT :count",
        &[
            (":after", Value::Integer(after.0)),
            (":count", number_value(count)),
        ],
    )?;
    rows.iter()
        .map(|row| {
            let id = content_id(row, 0)?;
            Ok(QueuedChange {
                id,
                change_number: ChangeNumber(integer(row, 2)?),
                content: read_stored(database, id)?,
            })
        })
        .collect()
}

/// Settles the change queue's row for `content` by the queue rule: removes it only if its number is still
/// `change_number`. Says whether it was removed.
pub fn settle_change(
    database: &mut impl Database,
    content: ContentId,
    change_number: ChangeNumber,
) -> Result<bool, StoreError> {
    let (kind, id) = kind_and_id(content);
    let removed = database.run(
        "DELETE FROM unsynced_changes \
         WHERE content_kind = :kind AND id = :id AND change_number = :change_number RETURNING id",
        &[
            (":kind", Value::Integer(kind)),
            (":id", id),
            (":change_number", Value::Integer(change_number.0)),
        ],
    )?;
    Ok(!removed.is_empty())
}

/// Queues every notebook, then every note, then every block, then the library's settings when it holds a synced value,
/// then its ignored words when it holds one, each with a new change number.
pub fn queue_everything(database: &mut impl Database) -> Result<(), StoreError> {
    database.run(
        "INSERT INTO unsynced_changes (content_kind, id, change_number) \
         SELECT content_kind, id, \
             (SELECT next_change_number FROM unsynced_change_numbers) \
             + row_number() OVER (ORDER BY content_kind, content_row) - 1 \
         FROM (SELECT 0 AS content_kind, notebook_row AS content_row, id FROM notebooks \
             UNION ALL SELECT 1, note_row, id FROM notes \
             UNION ALL SELECT 2, block_row, id FROM blocks \
             UNION ALL SELECT 3, 0, zeroblob(16) \
                 WHERE EXISTS (SELECT 1 FROM synced_settings WHERE notebook_row IS NULL) \
             UNION ALL SELECT 4, 0, zeroblob(16) WHERE EXISTS (SELECT 1 FROM ignored_words)) \
         WHERE true \
         ON CONFLICT (content_kind, id) DO UPDATE SET change_number = excluded.change_number",
        &[],
    )?;
    database.run(
        "UPDATE unsynced_change_numbers SET next_change_number = next_change_number \
         + (SELECT count(*) FROM notebooks) + (SELECT count(*) FROM notes) + (SELECT count(*) FROM blocks) \
         + EXISTS (SELECT 1 FROM synced_settings WHERE notebook_row IS NULL) \
         + EXISTS (SELECT 1 FROM ignored_words)",
        &[],
    )?;
    Ok(())
}
