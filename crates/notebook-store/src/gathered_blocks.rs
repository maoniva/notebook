use notebook_model::NoteBlock;

use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::rows::block_values;

const GATHER_BLOCK: &str = "INSERT INTO temp.gathered_blocks \
     (position, id, note_id, order_key, kind, checkbox_checked, indent, text, spans) \
     VALUES (:position, :id, :note_id, :order_key, :kind, :checkbox_checked, :indent, :text, :spans)";

const PUT_GATHERED_BLOCKS: &str = "INSERT INTO blocks (id, note_row, order_key, kind, checkbox_checked, indent, text, spans) \
     SELECT g.id, (SELECT note_row FROM notes WHERE id = g.note_id), g.order_key, g.kind, g.checkbox_checked, \
     g.indent, g.text, g.spans FROM temp.gathered_blocks AS g ORDER BY g.position \
     ON CONFLICT (id) DO UPDATE SET \
     note_row = excluded.note_row, order_key = excluded.order_key, kind = excluded.kind, \
     checkbox_checked = excluded.checkbox_checked, indent = excluded.indent, text = excluded.text, spans = excluded.spans";

/// Makes the connection's own table that blocks are gathered in before one statement writes them all.
pub fn make_gathered_blocks_table(database: &mut impl Database) -> Result<(), StoreError> {
    database.run_batch(
        "CREATE TEMP TABLE IF NOT EXISTS gathered_blocks (\
             position INTEGER PRIMARY KEY, id BLOB NOT NULL, note_id BLOB NOT NULL, order_key BLOB NOT NULL, \
             kind INTEGER NOT NULL, checkbox_checked INTEGER NOT NULL, indent INTEGER NOT NULL, text TEXT NOT NULL, \
             spans BLOB NOT NULL)",
    )?;
    Ok(())
}

/// Writes `blocks` with one statement, in order, inside the caller's transaction, which the caller rolls back when
/// this fails.
///
/// The search index writes out what a statement gave it when the statement ends, so a statement for each block would
/// write the index once for each.
pub fn put_blocks_in_one_statement<'a>(
    database: &mut impl Database,
    blocks: impl IntoIterator<Item = &'a NoteBlock>,
) -> Result<(), StoreError> {
    for (position, note_block) in (0..).zip(blocks) {
        let mut values = block_values(note_block.note, &note_block.block);
        values.push((":position", Value::Integer(position)));
        database.run(GATHER_BLOCK, &values)?;
    }
    database.run(PUT_GATHERED_BLOCKS, &[])?;
    database.run_batch("DELETE FROM temp.gathered_blocks")?;
    Ok(())
}
