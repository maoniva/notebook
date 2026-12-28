use notebook_model::{BlockId, ListNumbering, NoteId, NoteOrder, NotebookId};

use crate::database::{Database, Row, Value};
use crate::environments::use_environment;
use crate::error::StoreError;
use crate::library_file::{in_read_transaction, in_write_transaction};
use crate::list_numbering_above::list_numbering_above;
use crate::requests::{
    BlocksAround, BlocksRead, BlocksRequest, Direction, LaunchAnchor, LaunchPlace, LaunchRequest,
    LaunchedNotebook, NoteBlock, NotePart, NoteRequest, NoteSummary, NotebookSummary,
};
use crate::rows::{
    BLOCK_COLUMNS, block_from_row, id, id_value, integer, number_value, optional_integer,
    optional_text, text, time, whole_number,
};
use crate::walk::{
    WALK_START_COLUMNS, WalkStart, WalkWay, order_columns, order_columns_from_last, walk,
    walk_start_from_row,
};

/// The read at launch, in one transaction. `None` when the library holds no notebook.
pub fn read_at_launch(
    database: &mut impl Database,
    request: &LaunchRequest,
) -> Result<Option<LaunchedNotebook>, StoreError> {
    in_write_transaction(database, |database| {
        let notebooks = notebooks_by_name(database)?;
        if notebooks.is_empty() {
            return Ok(None);
        }
        let rows = database.run(
            "SELECT notebook_row, id, name FROM notebooks WHERE id = coalesce(:named, \
                 (SELECT n.id FROM saved_choices AS c JOIN notebooks AS n \
                     ON n.notebook_row = c.current_notebook_row WHERE c.only_row = 1), \
                 :first_by_name)",
            &[
                (
                    ":named",
                    request
                        .notebook
                        .map_or(Value::Null, |notebook| id_value(notebook.id())),
                ),
                (":first_by_name", id_value(notebooks[0].id.id())),
            ],
        )?;
        let notebook = rows.first().ok_or(StoreError::UnknownNotebook)?;
        let notebook_row = integer(notebook, 0)?;
        let note_order = match request.note_order {
            Some(note_order) => note_order,
            None => saved_note_order(database)?,
        };
        let environment_row = use_environment(database, &request.environment, request.now)?;
        let read_notes = ReadNotes {
            notebook_row,
            environment_row,
            note_order,
        };
        let notes = note_summaries(database, read_notes)?;
        let anchor = launch_anchor(database, read_notes, request.opens_at)?;
        let (blocks, list_numbering) = match &anchor {
            Some((_, start)) => {
                let around = blocks_around(
                    database,
                    start,
                    note_order,
                    (request.blocks_before, request.blocks_after),
                )?;
                (around.blocks, around.list_numbering)
            }
            None => (Vec::new(), ListNumbering::default()),
        };
        Ok(Some(LaunchedNotebook {
            notebooks,
            id: NotebookId::new(id(notebook, 1)?),
            name: text(notebook, 2)?.to_owned(),
            note_order,
            notes,
            viewport_anchor: anchor.map(|(anchor, _)| anchor),
            blocks,
            list_numbering,
        }))
    })
}

fn saved_note_order(database: &mut impl Database) -> Result<NoteOrder, StoreError> {
    let rows = database.run(
        "SELECT note_order FROM saved_choices WHERE only_row = 1",
        &[],
    )?;
    rows.first().map_or(Ok(NoteOrder::Written), |row| {
        let number = integer(row, 0)?;
        NoteOrder::from_stored_number(number)
            .ok_or_else(|| StoreError::BadRow(format!("no note order is stored as {number}")))
    })
}

#[derive(Clone, Copy)]
struct ReadNotes {
    notebook_row: i64,
    environment_row: i64,
    note_order: NoteOrder,
}

pub fn notebooks_by_name(database: &mut impl Database) -> Result<Vec<NotebookSummary>, StoreError> {
    let rows = database.run(
        "SELECT id, name, (SELECT count(*) FROM notes \
             WHERE notes.notebook_row = notebooks.notebook_row AND deleted IS NULL) \
         FROM notebooks ORDER BY name COLLATE NOCASE, id",
        &[],
    )?;
    rows.iter()
        .map(|row| {
            Ok(NotebookSummary {
                id: NotebookId::new(id(row, 0)?),
                name: text(row, 1)?.to_owned(),
                note_count: whole_number(row, 2)?,
            })
        })
        .collect()
}

/// The blocks beside a block, in notebook order, in one transaction.
pub fn read_blocks(
    database: &mut impl Database,
    request: &BlocksRequest,
) -> Result<BlocksRead, StoreError> {
    in_read_transaction(database, |database| {
        let rows = database.run(
            &format!(
                "SELECT {WALK_START_COLUMNS} \
                 FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row \
                 WHERE b.id = :block_id AND n.deleted IS NULL"
            ),
            &[(":block_id", id_value(request.from.id()))],
        )?;
        let row = rows.first().ok_or(StoreError::UnknownBlock)?;
        let start = walk_start_from_row(row, 0, false)?;
        let limit = whole_count(request.count);
        let way = WalkWay {
            direction: request.direction,
            note_order: request.note_order,
        };
        let mut blocks = walk(database, &start, way, limit)?;
        let list_numbering = match request.direction {
            Direction::Forward => None,
            Direction::Backward => {
                blocks.reverse();
                Some(list_numbering_before(database, &blocks)?)
            }
        };
        Ok(BlocksRead {
            blocks,
            list_numbering,
        })
    })
}

/// Blocks of one note, in notebook order, in one transaction.
pub fn read_note(
    database: &mut impl Database,
    request: &NoteRequest,
) -> Result<BlocksRead, StoreError> {
    in_read_transaction(database, |database| {
        let rows = database.run(
            "SELECT note_row FROM notes WHERE id = :note_id",
            &[(":note_id", id_value(request.note.id()))],
        )?;
        let note_row = integer(rows.first().ok_or(StoreError::UnknownNote)?, 0)?;
        let (order, limit) = match request.part {
            NotePart::First(count) => ("ASC", Some(count)),
            NotePart::Last(count) => ("DESC", Some(count)),
            NotePart::Whole => ("ASC", None),
        };
        let mut values = vec![(":note_row", Value::Integer(note_row))];
        let limit_clause = limit.map_or("", |count| {
            values.push((":count", number_value(count)));
            "LIMIT :count"
        });
        let rows = database.run(
            &format!(
                "SELECT {BLOCK_COLUMNS} FROM blocks WHERE note_row = :note_row \
                 ORDER BY order_key {order} {limit_clause}"
            ),
            &values,
        )?;
        let mut blocks = rows
            .iter()
            .map(|row| {
                Ok(NoteBlock {
                    note: request.note,
                    block: block_from_row(row, 0)?,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        if matches!(request.part, NotePart::Last(_)) {
            blocks.reverse();
        }
        let list_numbering = Some(list_numbering_before(database, &blocks)?);
        Ok(BlocksRead {
            blocks,
            list_numbering,
        })
    })
}

/// The columns of a note's summary, from `notes` as `n` and its height in `note_heights` as `h`.
pub const NOTE_SUMMARY_COLUMNS: &str = "n.id, n.created, n.modified, n.block_count, n.text_bytes, \
     n.large_heading_count, n.small_heading_count, h.height, n.preview, n.written";

fn note_summaries(
    database: &mut impl Database,
    read_notes: ReadNotes,
) -> Result<Vec<NoteSummary>, StoreError> {
    let order = order_columns(read_notes.note_order);
    let rows = database.run(
        &format!(
            "SELECT {NOTE_SUMMARY_COLUMNS} \
             FROM notes AS n \
             LEFT JOIN note_heights AS h ON h.note_row = n.note_row AND h.environment_row = :environment_row \
             WHERE n.notebook_row = :notebook_row AND n.deleted IS NULL \
             ORDER BY {order}"
        ),
        &[
            (":notebook_row", Value::Integer(read_notes.notebook_row)),
            (":environment_row", Value::Integer(read_notes.environment_row)),
        ],
    )?;
    rows.iter().map(note_summary_from_row).collect()
}

/// A note's summary from a row of the columns [`NOTE_SUMMARY_COLUMNS`] names, in its order.
pub fn note_summary_from_row(row: &Row) -> Result<NoteSummary, StoreError> {
    Ok(NoteSummary {
        id: NoteId::new(id(row, 0)?),
        created: time(row, 1)?,
        modified: time(row, 2)?,
        block_count: whole_number(row, 3)?,
        text_bytes: whole_number(row, 4)?,
        large_heading_count: whole_number(row, 5)?,
        small_heading_count: whole_number(row, 6)?,
        height: optional_integer(row, 7)?
            .map(u32::try_from)
            .transpose()
            .map_err(|error| {
                StoreError::BadRow(format!("a note height is out of range: {error}"))
            })?,
        preview: optional_text(row, 8)?,
        written: optional_integer(row, 9)?
            .map(i32::try_from)
            .transpose()
            .map_err(|error| {
                StoreError::BadRow(format!("a written day is out of range: {error}"))
            })?,
    })
}

const DISTANCE_BELOW_VIEWPORT_TOP_COLUMN: usize = column_count(WALK_START_COLUMNS) + 1;
const HEIGHT_ABOVE_IN_NOTE_COLUMN: usize = DISTANCE_BELOW_VIEWPORT_TOP_COLUMN + 1;
const ENVIRONMENT_ROW_COLUMN: usize = DISTANCE_BELOW_VIEWPORT_TOP_COLUMN + 2;

const fn column_count(columns: &str) -> usize {
    let bytes = columns.as_bytes();
    let mut count = 1;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b',' {
            count += 1;
        }
        index += 1;
    }
    count
}

fn launch_anchor(
    database: &mut impl Database,
    read_notes: ReadNotes,
    opens_at: LaunchPlace,
) -> Result<Option<(LaunchAnchor, WalkStart)>, StoreError> {
    if opens_at == LaunchPlace::NotebookEnd {
        return last_block_of_notebook(database, read_notes);
    }
    let ReadNotes {
        notebook_row,
        environment_row,
        ..
    } = read_notes;
    let saved = database.run(
        &format!(
            "SELECT b.id, {WALK_START_COLUMNS}, a.distance_below_viewport_top, a.height_above_in_note, \
             a.environment_row \
             FROM saved_viewport_anchors AS a \
             JOIN blocks AS b ON b.block_row = a.block_row JOIN notes AS n ON n.note_row = b.note_row \
             WHERE a.notebook_row = :notebook_row AND n.notebook_row = :notebook_row AND n.deleted IS NULL"
        ),
        &[(":notebook_row", Value::Integer(notebook_row))],
    )?;
    if let Some(row) = saved.first() {
        let measured_here = optional_integer(row, ENVIRONMENT_ROW_COLUMN)? == Some(environment_row);
        let height_above =
            optional_integer(row, HEIGHT_ABOVE_IN_NOTE_COLUMN)?.filter(|_| measured_here);
        let distance = integer(row, DISTANCE_BELOW_VIEWPORT_TOP_COLUMN)?;
        let anchor = anchor_from_row(row, Some(distance), height_above)?;
        return Ok(Some(anchor));
    }
    last_block_of_notebook(database, read_notes)
}

fn last_block_of_notebook(
    database: &mut impl Database,
    read_notes: ReadNotes,
) -> Result<Option<(LaunchAnchor, WalkStart)>, StoreError> {
    let ReadNotes {
        notebook_row,
        note_order,
        ..
    } = read_notes;
    let last_note = order_columns_from_last(note_order);
    let last = database.run(
        &format!(
            "SELECT b.id, {WALK_START_COLUMNS} FROM notes AS n JOIN blocks AS b ON b.note_row = n.note_row \
             WHERE n.notebook_row = :notebook_row AND n.deleted IS NULL \
             ORDER BY {last_note}, b.order_key DESC LIMIT 1"
        ),
        &[(":notebook_row", Value::Integer(notebook_row))],
    )?;
    last.first()
        .map(|row| anchor_from_row(row, None, None))
        .transpose()
}

fn anchor_from_row(
    row: &Row,
    distance_below_viewport_top: Option<i64>,
    height_above_in_note: Option<i64>,
) -> Result<(LaunchAnchor, WalkStart), StoreError> {
    let start = walk_start_from_row(row, 1, true)?;
    let out_of_range =
        |error| StoreError::BadRow(format!("a saved viewport anchor is out of range: {error}"));
    let anchor = LaunchAnchor {
        note: start.note.id,
        block: BlockId::new(id(row, 0)?),
        distance_below_viewport_top: distance_below_viewport_top
            .map(i32::try_from)
            .transpose()
            .map_err(out_of_range)?,
        height_above_in_note: height_above_in_note
            .map(u32::try_from)
            .transpose()
            .map_err(out_of_range)?,
    };
    Ok((anchor, start))
}

/// Up to `blocks_before` blocks before `start`'s block and up to `blocks_after` from it on, crossing from note to
/// note in `note_order`, with where `start`'s block is among them.
pub fn blocks_around(
    database: &mut impl Database,
    start: &WalkStart,
    note_order: NoteOrder,
    (blocks_before, blocks_after): (u32, u32),
) -> Result<BlocksAround, StoreError> {
    let before_start = WalkStart {
        with_start_block: false,
        ..start.clone()
    };
    let before = whole_count(blocks_before);
    let after = whole_count(blocks_after);
    let backward = WalkWay {
        direction: Direction::Backward,
        note_order,
    };
    let forward = WalkWay {
        direction: Direction::Forward,
        note_order,
    };
    let mut blocks = walk(database, &before_start, backward, before)?;
    blocks.reverse();
    let place_index = blocks.len();
    blocks.extend(walk(database, start, forward, after)?);
    let list_numbering = list_numbering_before(database, &blocks)?;
    Ok(BlocksAround {
        blocks,
        place_index,
        list_numbering,
    })
}

fn list_numbering_before(
    database: &mut impl Database,
    blocks: &[NoteBlock],
) -> Result<ListNumbering, StoreError> {
    blocks.first().map_or_else(
        || Ok(ListNumbering::default()),
        |first| list_numbering_above(database, first),
    )
}

fn whole_count(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
