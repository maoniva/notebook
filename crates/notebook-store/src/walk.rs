use notebook_model::{NoteId, NoteOrder, Time};

use crate::database::{Database, Row, Value};
use crate::error::StoreError;
use crate::requests::{Direction, NoteBlock};
use crate::rows::{
    BLOCK_COLUMNS, block_from_row, bytes, id, id_value, integer, number_value, time, time_value,
};

/// A note, as the walk through a notebook holds it between two statements: its rows and the values that place it
/// in each note order, as stored.
#[derive(Clone, Copy, Debug)]
pub struct NotePlace {
    pub notebook_row: i64,
    pub note_row: i64,
    pub id: NoteId,
    pub created: Time,
    pub modified: Time,
    pub written_or_created_day: i64,
}

/// The columns of `notes` that a [`NotePlace`] is read from after its notebook row, in order, for a table named `n`.
pub const NOTE_PLACE_COLUMNS: &str =
    "n.note_row, n.id, n.created, n.modified, n.written_or_created_day";

/// The note place in the columns of [`NOTE_PLACE_COLUMNS`] from column `first` on, in `notebook_row`.
pub fn note_place_from_row(
    row: &Row,
    first: usize,
    notebook_row: i64,
) -> Result<NotePlace, StoreError> {
    Ok(NotePlace {
        notebook_row,
        note_row: integer(row, first)?,
        id: NoteId::new(id(row, first + 1)?),
        created: time(row, first + 2)?,
        modified: time(row, first + 3)?,
        written_or_created_day: integer(row, first + 4)?,
    })
}

/// The columns of `notes`, for a table named `n`, that order its notes in `note_order`, ending in the id.
pub const fn order_columns(note_order: NoteOrder) -> &'static str {
    match note_order {
        NoteOrder::Written => "n.written_or_created_day, n.created, n.id",
        NoteOrder::Created => "n.created, n.id",
        NoteOrder::Modified => "n.modified, n.id",
    }
}

/// The same columns, each taken the other way, for the notes in `note_order` from the last.
pub const fn order_columns_from_last(note_order: NoteOrder) -> &'static str {
    match note_order {
        NoteOrder::Written => "n.written_or_created_day DESC, n.created DESC, n.id DESC",
        NoteOrder::Created => "n.created DESC, n.id DESC",
        NoteOrder::Modified => "n.modified DESC, n.id DESC",
    }
}

/// Where a walk starts: a block's order key in a note, and whether the walk reads that block too.
#[derive(Clone, Debug)]
pub struct WalkStart {
    pub note: NotePlace,
    pub order_key: Vec<u8>,
    pub with_start_block: bool,
}

/// The columns a [`WalkStart`] is read from, for `notes` named `n` and `blocks` named `b`.
pub const WALK_START_COLUMNS: &str = "n.notebook_row, n.note_row, n.id, n.created, n.modified, n.written_or_created_day, b.order_key";

/// The start of a walk from a row that holds the columns of [`WALK_START_COLUMNS`] from column `first` on.
pub fn walk_start_from_row(
    row: &Row,
    first: usize,
    with_start_block: bool,
) -> Result<WalkStart, StoreError> {
    Ok(WalkStart {
        note: note_place_from_row(row, first + 1, integer(row, first)?)?,
        order_key: bytes(row, first + 6)?.to_vec(),
        with_start_block,
    })
}

/// How a walk goes: which way, and in which note order.
#[derive(Clone, Copy, Debug)]
pub struct WalkWay {
    pub direction: Direction,
    pub note_order: NoteOrder,
}

/// Reads up to `limit` blocks from `start` in `direction`, crossing from note to note in notebook order. The blocks
/// come back in the order they were walked.
pub fn walk(
    database: &mut impl Database,
    start: &WalkStart,
    way: WalkWay,
    limit: usize,
) -> Result<Vec<NoteBlock>, StoreError> {
    let direction = way.direction;
    let mut blocks = Vec::new();
    let mut note = start.note;
    let mut from_key = Some((start.order_key.as_slice(), start.with_start_block));
    while blocks.len() < limit {
        let remaining = limit - blocks.len();
        let note_read = NoteRead {
            note: &note,
            from_key,
            direction,
        };
        for row in blocks_of_note(database, &note_read, remaining)? {
            blocks.push(NoteBlock {
                note: note.id,
                block: block_from_row(&row, 0)?,
            });
        }
        if blocks.len() >= limit {
            break;
        }
        let Some(next) = next_note(database, &note, way)? else {
            break;
        };
        note = next;
        from_key = None;
    }
    Ok(blocks)
}

struct NoteRead<'walk> {
    note: &'walk NotePlace,
    from_key: Option<(&'walk [u8], bool)>,
    direction: Direction,
}

fn blocks_of_note(
    database: &mut impl Database,
    note_read: &NoteRead<'_>,
    remaining: usize,
) -> Result<Vec<Row>, StoreError> {
    let NoteRead {
        note,
        from_key,
        direction,
    } = *note_read;
    let order = match direction {
        Direction::Forward => "ASC",
        Direction::Backward => "DESC",
    };
    let key_condition = match (from_key, direction) {
        (None, _) => "",
        (Some((_, true)), Direction::Forward) => "AND order_key >= :order_key",
        (Some((_, false)), Direction::Forward) => "AND order_key > :order_key",
        (Some((_, true)), Direction::Backward) => "AND order_key <= :order_key",
        (Some((_, false)), Direction::Backward) => "AND order_key < :order_key",
    };
    let mut values = vec![
        (":note_row", Value::Integer(note.note_row)),
        (
            ":remaining",
            number_value(i64::try_from(remaining).unwrap_or(i64::MAX)),
        ),
    ];
    if let Some((order_key, _)) = from_key {
        values.push((":order_key", Value::Bytes(order_key.to_vec())));
    }
    let sql = format!(
        "SELECT {BLOCK_COLUMNS} FROM blocks WHERE note_row = :note_row {key_condition} \
         ORDER BY order_key {order} LIMIT :remaining"
    );
    Ok(database.run(&sql, &values)?)
}

fn next_note(
    database: &mut impl Database,
    note: &NotePlace,
    way: WalkWay,
) -> Result<Option<NotePlace>, StoreError> {
    let (columns, values) = match way.note_order {
        NoteOrder::Written => (
            "(n.written_or_created_day, n.created, n.id)",
            "(:written_or_created_day, :created, :note_id)",
        ),
        NoteOrder::Created => ("(n.created, n.id)", "(:created, :note_id)"),
        NoteOrder::Modified => ("(n.modified, n.id)", "(:modified, :note_id)"),
    };
    let (comparison, order) = match way.direction {
        Direction::Forward => (">", order_columns(way.note_order)),
        Direction::Backward => ("<", order_columns_from_last(way.note_order)),
    };
    let mut bound = vec![
        (":notebook_row", Value::Integer(note.notebook_row)),
        (":note_id", id_value(note.id.id())),
    ];
    match way.note_order {
        NoteOrder::Written => {
            bound.push((
                ":written_or_created_day",
                Value::Integer(note.written_or_created_day),
            ));
            bound.push((":created", time_value(note.created)));
        }
        NoteOrder::Created => bound.push((":created", time_value(note.created))),
        NoteOrder::Modified => bound.push((":modified", time_value(note.modified))),
    }
    let sql = format!(
        "SELECT {NOTE_PLACE_COLUMNS} FROM notes AS n \
         WHERE n.notebook_row = :notebook_row AND n.deleted IS NULL AND {columns} {comparison} {values} \
         ORDER BY {order} LIMIT 1"
    );
    let rows = database.run(&sql, &bound)?;
    rows.first()
        .map(|row| note_place_from_row(row, 0, note.notebook_row))
        .transpose()
}
