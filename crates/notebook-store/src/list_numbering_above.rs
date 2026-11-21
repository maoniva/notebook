use notebook_model::{Indent, ListNumbering, ListNumberingAbove, NoteBlock};

use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::rows::{
    bad_row, bytes, id_value, integer, kind_from_numbers, number_value, whole_number,
};

const FIRST_PAGE_ROWS: u32 = 16;
const LARGEST_PAGE_ROWS: u32 = 4_096;

/// The list numbering in force before `first`, the first block of a read, counted back through the blocks above it
/// in its note from their kinds and indents alone, a page of rows at a time, each page four times the one before up to a limit, until no block further up changes it.
pub fn list_numbering_above(
    database: &mut impl Database,
    first: &NoteBlock,
) -> Result<ListNumbering, StoreError> {
    let mut counting = ListNumberingAbove::new(first.note);
    let mut below_key = first.block.order_key().as_bytes().to_vec();
    let mut page_rows = FIRST_PAGE_ROWS;
    loop {
        let rows = database.run(
            "SELECT order_key, kind, checkbox_checked, indent FROM blocks \
             WHERE note_row = (SELECT note_row FROM notes WHERE id = :note_id) AND order_key < :order_key \
             ORDER BY order_key DESC LIMIT :page",
            &[
                (":note_id", id_value(first.note.id())),
                (":order_key", Value::Bytes(below_key.clone())),
                (":page", number_value(page_rows)),
            ],
        )?;
        for row in &rows {
            let kind = kind_from_numbers(integer(row, 1)?, integer(row, 2)?)?;
            let indent =
                Indent::new(whole_number(row, 3)?).map_err(|error| bad_row(error.to_string()))?;
            counting.take_block_above(kind, indent);
            if counting.is_settled() {
                return Ok(counting.list_numbering());
            }
        }
        match rows.last() {
            Some(last) if rows.len() == whole_count(page_rows) => {
                below_key = bytes(last, 0)?.to_vec();
                page_rows = (page_rows * 4).min(LARGEST_PAGE_ROWS);
            }
            _ => return Ok(counting.list_numbering()),
        }
    }
}

fn whole_count(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
