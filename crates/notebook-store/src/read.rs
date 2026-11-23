use notebook_model::{BlockId, ListNumbering, NoteId, NotebookId};

use crate::database::{Database, Row, Value};
use crate::environments::use_environment;
use crate::error::StoreError;
use crate::library_file::{in_read_transaction, in_write_transaction};
use crate::list_numbering_above::list_numbering_above;
use crate::requests::{
    BlocksAround, BlocksRead, BlocksRequest, Direction, LaunchAnchor, LaunchRequest,
    LaunchedNotebook, NoteBlock, NotePart, NoteRequest, NoteSummary, NotebookSummary,
};
use crate::rows::{
    BLOCK_COLUMNS, block_from_row, id, id_value, integer, number_value, optional_integer,
    optional_text, text, time, whole_number,
};
use crate::walk::{WalkStart, walk, walk_start_from_row};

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
        let environment_row = use_environment(database, &request.environment, request.now)?;
        let notes = note_summaries(database, notebook_row, environment_row)?;
        let anchor = launch_anchor(database, notebook_row, environment_row)?;
        let (blocks, list_numbering) = match &anchor {
            Some((_, start)) => {
                let around =
                    blocks_around(database, start, request.blocks_before, request.blocks_after)?;
                (around.blocks, around.list_numbering)
            }
            None => (Vec::new(), ListNumbering::default()),
        };
        Ok(Some(LaunchedNotebook {
            notebooks,
            id: NotebookId::new(id(notebook, 1)?),
            name: text(notebook, 2)?.to_owned(),
            notes,
            viewport_anchor: anchor.map(|(anchor, _)| anchor),
            blocks,
            list_numbering,
        }))
    })
}

/// Every notebook, by name without regard to case, with how many notes each holds.
fn notebooks_by_name(database: &mut impl Database) -> Result<Vec<NotebookSummary>, StoreError> {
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
            "SELECT n.notebook_row, n.note_row, n.id, n.created, b.order_key \
             FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row WHERE b.id = :block_id",
            &[(":block_id", id_value(request.from.id()))],
        )?;
        let row = rows.first().ok_or(StoreError::UnknownBlock)?;
        let start = walk_start_from_row(row, 0, false)?;
        let limit = whole_count(request.count);
        let mut blocks = walk(database, &start, request.direction, limit)?;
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

fn note_summaries(
    database: &mut impl Database,
    notebook_row: i64,
    environment_row: i64,
) -> Result<Vec<NoteSummary>, StoreError> {
    let rows = database.run(
        "SELECT n.id, n.created, n.modified, n.block_count, n.text_bytes, n.large_heading_count, \
         n.small_heading_count, h.height, n.preview \
         FROM notes AS n \
         LEFT JOIN note_heights AS h ON h.note_row = n.note_row AND h.environment_row = :environment_row \
         WHERE n.notebook_row = :notebook_row \
         ORDER BY n.created, n.id",
        &[
            (":notebook_row", Value::Integer(notebook_row)),
            (":environment_row", Value::Integer(environment_row)),
        ],
    )?;
    rows.iter()
        .map(|row| {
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
            })
        })
        .collect()
}

const ANCHOR_START_COLUMNS: &str = "b.id, n.notebook_row, n.note_row, n.id, n.created, b.order_key";
const DISTANCE_BELOW_VIEWPORT_TOP_COLUMN: usize = column_count(ANCHOR_START_COLUMNS);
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
    notebook_row: i64,
    environment_row: i64,
) -> Result<Option<(LaunchAnchor, WalkStart)>, StoreError> {
    let notebook = [(":notebook_row", Value::Integer(notebook_row))];
    let saved = database.run(
        &format!(
            "SELECT {ANCHOR_START_COLUMNS}, a.distance_below_viewport_top, a.height_above_in_note, a.environment_row \
             FROM saved_viewport_anchors AS a \
             JOIN blocks AS b ON b.block_row = a.block_row JOIN notes AS n ON n.note_row = b.note_row \
             WHERE a.notebook_row = :notebook_row"
        ),
        &notebook,
    )?;
    if let Some(row) = saved.first() {
        let measured_here = optional_integer(row, ENVIRONMENT_ROW_COLUMN)? == Some(environment_row);
        let height_above =
            optional_integer(row, HEIGHT_ABOVE_IN_NOTE_COLUMN)?.filter(|_| measured_here);
        let distance = integer(row, DISTANCE_BELOW_VIEWPORT_TOP_COLUMN)?;
        let anchor = anchor_from_row(row, Some(distance), height_above)?;
        return Ok(Some(anchor));
    }
    let newest = database.run(
        &format!(
            "SELECT {ANCHOR_START_COLUMNS} FROM notes AS n JOIN blocks AS b ON b.note_row = n.note_row \
             WHERE n.notebook_row = :notebook_row ORDER BY n.created DESC, n.id DESC, b.order_key DESC LIMIT 1"
        ),
        &notebook,
    )?;
    newest
        .first()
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

/// Up to `blocks_before` blocks before `start`'s block and up to `blocks_after` from it on, in notebook order, with
/// where `start`'s block is among them.
pub fn blocks_around(
    database: &mut impl Database,
    start: &WalkStart,
    blocks_before: u32,
    blocks_after: u32,
) -> Result<BlocksAround, StoreError> {
    let before_start = WalkStart {
        with_start_block: false,
        ..start.clone()
    };
    let before = whole_count(blocks_before);
    let after = whole_count(blocks_after);
    let mut blocks = walk(database, &before_start, Direction::Backward, before)?;
    blocks.reverse();
    let place_index = blocks.len();
    blocks.extend(walk(database, start, Direction::Forward, after)?);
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
