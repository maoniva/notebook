use notebook_model::{NoteId, Time};

use crate::database::{Database, Row, Value};
use crate::error::StoreError;
use crate::requests::{Direction, NoteBlock};
use crate::rows::{
    BLOCK_COLUMNS, block_from_row, bytes, id, integer, number_value, time, time_value,
};

/// A note, as the walk through a notebook holds it between two statements.
#[derive(Clone, Copy, Debug)]
pub struct NotePlace {
    pub notebook_row: i64,
    pub note_row: i64,
    pub id: NoteId,
    pub created: Time,
}

/// Where a walk starts: a block's order key in a note, and whether the walk reads that block too.
#[derive(Clone, Debug)]
pub struct WalkStart {
    pub note: NotePlace,
    pub order_key: Vec<u8>,
    pub with_start_block: bool,
}

/// The start of a walk from a row that holds, from column `first` on: notebook row, note row, note id, created and
/// order key.
pub fn walk_start_from_row(
    row: &Row,
    first: usize,
    with_start_block: bool,
) -> Result<WalkStart, StoreError> {
    Ok(WalkStart {
        note: NotePlace {
            notebook_row: integer(row, first)?,
            note_row: integer(row, first + 1)?,
            id: NoteId::new(id(row, first + 2)?),
            created: time(row, first + 3)?,
        },
        order_key: bytes(row, first + 4)?.to_vec(),
        with_start_block,
    })
}

/// Reads up to `limit` blocks from `start` in `direction`, crossing from note to note in notebook order. The blocks
/// come back in the order they were walked.
pub fn walk(
    database: &mut impl Database,
    start: &WalkStart,
    direction: Direction,
    limit: usize,
) -> Result<Vec<NoteBlock>, StoreError> {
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
        let Some(next) = next_note(database, &note, direction)? else {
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
    direction: Direction,
) -> Result<Option<NotePlace>, StoreError> {
    let sql = match direction {
        Direction::Forward => {
            "SELECT note_row, id, created FROM notes \
             WHERE notebook_row = :notebook_row AND (created, id) > (:created, :note_id) \
             ORDER BY created, id LIMIT 1"
        }
        Direction::Backward => {
            "SELECT note_row, id, created FROM notes \
             WHERE notebook_row = :notebook_row AND (created, id) < (:created, :note_id) \
             ORDER BY created DESC, id DESC LIMIT 1"
        }
    };
    let rows = database.run(
        sql,
        &[
            (":notebook_row", Value::Integer(note.notebook_row)),
            (":created", time_value(note.created)),
            (":note_id", Value::Bytes(note.id.id().to_bytes().to_vec())),
        ],
    )?;
    rows.first()
        .map(|row| {
            Ok(NotePlace {
                notebook_row: note.notebook_row,
                note_row: integer(row, 0)?,
                id: NoteId::new(id(row, 1)?),
                created: time(row, 2)?,
            })
        })
        .transpose()
}
