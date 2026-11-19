use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::library_file::in_read_transaction;
use crate::read::blocks_around;
use crate::requests::{BlocksAround, PlaceRequest};
use crate::rows::{bytes, id_value, integer, number_value, time};
use crate::walk::{NotePlace, WalkStart};

/// The blocks around a place in a note, in notebook order, in one transaction.
pub fn read_around(
    database: &mut impl Database,
    request: &PlaceRequest,
) -> Result<BlocksAround, StoreError> {
    in_read_transaction(database, |database| {
        let rows = database.run(
            "SELECT notebook_row, note_row, created FROM notes WHERE id = :note_id",
            &[(":note_id", id_value(request.note.id()))],
        )?;
        let row = rows.first().ok_or(StoreError::UnknownNote)?;
        let note = NotePlace {
            notebook_row: integer(row, 0)?,
            note_row: integer(row, 1)?,
            id: request.note,
            created: time(row, 2)?,
        };
        let start = WalkStart {
            order_key: order_key_at(database, note.note_row, request.order)?,
            note,
            with_start_block: true,
        };
        blocks_around(
            database,
            &start,
            request.blocks_before,
            request.blocks_after,
        )
    })
}

fn order_key_at(
    database: &mut impl Database,
    note_row: i64,
    order: u64,
) -> Result<Vec<u8>, StoreError> {
    let note = (":note_row", Value::Integer(note_row));
    let at_order = database.run(
        "SELECT order_key FROM blocks WHERE note_row = :note_row \
         ORDER BY order_key LIMIT 1 OFFSET :order",
        &[
            note.clone(),
            (
                ":order",
                number_value(i64::try_from(order).unwrap_or(i64::MAX)),
            ),
        ],
    )?;
    let rows = if at_order.is_empty() {
        database.run(
            "SELECT order_key FROM blocks WHERE note_row = :note_row \
             ORDER BY order_key DESC LIMIT 1",
            &[note],
        )?
    } else {
        at_order
    };
    let row = rows.first().ok_or(StoreError::UnknownNote)?;
    Ok(bytes(row, 0)?.to_vec())
}
