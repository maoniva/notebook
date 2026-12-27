use notebook_model::{BlockId, NoteBlock, NoteId};

use crate::choices::save_choices;
use crate::database::{Database, Value};
use crate::environments::use_environment;
use crate::error::StoreError;
use crate::gathered_blocks::put_blocks_in_one_statement;
use crate::ignored_words::write_ignored_words;
use crate::last_in_use::save_last_in_use;
use crate::library_file::in_write_transaction;
use crate::requests::{NoteToPut, NotebookToPut, Save, ViewportAnchorToSave};
use crate::rows::{block_values, id_value, number_value, time_value};
use crate::settings::write_settings;
use crate::sidebars::save_sidebars;
use crate::window_place::save_window_place;

/// Writes `save` in one transaction, which rolls back whole when any step fails.
pub fn write_save(database: &mut impl Database, save: &Save) -> Result<(), StoreError> {
    in_write_transaction(database, |database| {
        for notebook in &save.notebooks {
            put_notebook(database, notebook)?;
        }
        for note in &save.notes {
            put_note(database, note)?;
        }
        for &block in &save.blocks_to_remove {
            remove_block(database, block)?;
        }
        for note_block in &save.blocks {
            free_block_place(database, note_block)?;
        }
        put_blocks(database, &save.blocks)?;
        for &note in &save.notes_to_remove {
            remove_note(database, note)?;
        }
        let environment_row = match &save.environment {
            Some(measured) => Some(use_environment(
                database,
                &measured.environment,
                measured.used_at,
            )?),
            None => None,
        };
        save_heights(database, save, environment_row)?;
        if let Some(anchor) = &save.viewport_anchor {
            save_viewport_anchor(database, anchor, environment_row)?;
        }
        write_settings(database, &save.settings)?;
        write_ignored_words(database, &save.ignored_words)?;
        if let Some(place) = &save.window_place {
            save_window_place(database, place)?;
        }
        if let Some(sidebars) = &save.sidebars {
            save_sidebars(database, sidebars)?;
        }
        if let Some(choices) = save.choices {
            save_choices(database, choices)?;
        }
        if let Some(last_in_use) = save.last_in_use {
            save_last_in_use(database, last_in_use)?;
        }
        for &notebook in &save.notebooks_to_remove {
            database.run(
                "DELETE FROM notebooks WHERE id = :id",
                &[(":id", id_value(notebook.id()))],
            )?;
        }
        Ok(())
    })
}

const FREE_BLOCK_PLACE: &str = "DELETE FROM blocks WHERE id = :id \
     AND (order_key <> :order_key OR note_row IS NOT (SELECT note_row FROM notes WHERE id = :note_id))";

const PUT_BLOCK: &str = "INSERT INTO blocks (id, note_row, order_key, kind, checkbox_checked, indent, text, spans) \
     VALUES (:id, (SELECT note_row FROM notes WHERE id = :note_id), :order_key, :kind, :checkbox_checked, :indent, :text, \
     :spans) \
     ON CONFLICT (id) DO UPDATE SET \
     note_row = excluded.note_row, order_key = excluded.order_key, kind = excluded.kind, \
     checkbox_checked = excluded.checkbox_checked, indent = excluded.indent, text = excluded.text, spans = excluded.spans";

const PUT_NOTEBOOK_KEEPING_CREATED: &str = "INSERT INTO notebooks (id, name, created) \
     VALUES (:id, :name, :created) ON CONFLICT (id) DO UPDATE SET name = excluded.name";

pub const PUT_NOTEBOOK_WITH_CREATED: &str = "INSERT INTO notebooks (id, name, created) \
     VALUES (:id, :name, :created) \
     ON CONFLICT (id) DO UPDATE SET name = excluded.name, created = excluded.created";

fn put_notebook(database: &mut impl Database, notebook: &NotebookToPut) -> Result<(), StoreError> {
    put_notebook_by(database, PUT_NOTEBOOK_KEEPING_CREATED, notebook)
}

pub fn put_notebook_by(
    database: &mut impl Database,
    statement: &str,
    notebook: &NotebookToPut,
) -> Result<(), StoreError> {
    database.run(
        statement,
        &[
            (":id", id_value(notebook.id.id())),
            (":name", Value::Text(notebook.name.clone())),
            (":created", time_value(notebook.created)),
        ],
    )?;
    Ok(())
}

pub fn put_note(database: &mut impl Database, note: &NoteToPut) -> Result<(), StoreError> {
    database.run(
        "INSERT INTO notes (id, notebook_row, created, modified, written, deleted) \
         VALUES (:id, (SELECT notebook_row FROM notebooks WHERE id = :notebook_id), :created, :modified, :written, \
         :deleted) \
         ON CONFLICT (id) DO UPDATE SET \
         notebook_row = excluded.notebook_row, created = excluded.created, modified = excluded.modified, \
         written = excluded.written, deleted = excluded.deleted",
        &[
            (":id", id_value(note.id.id())),
            (":notebook_id", id_value(note.notebook.id())),
            (":created", time_value(note.created)),
            (":modified", time_value(note.modified)),
            (
                ":written",
                note.written.map_or(Value::Null, number_value),
            ),
            (":deleted", note.deleted.map_or(Value::Null, time_value)),
        ],
    )?;
    Ok(())
}

fn free_block_place(
    database: &mut impl Database,
    note_block: &NoteBlock,
) -> Result<(), StoreError> {
    database.run(
        FREE_BLOCK_PLACE,
        &[
            (":id", id_value(note_block.block.id().id())),
            (":note_id", id_value(note_block.note.id())),
            (
                ":order_key",
                Value::Bytes(note_block.block.order_key().as_bytes().to_vec()),
            ),
        ],
    )?;
    Ok(())
}

pub fn put_block(database: &mut impl Database, note_block: &NoteBlock) -> Result<(), StoreError> {
    database.run(PUT_BLOCK, &block_values(note_block.note, &note_block.block))?;
    Ok(())
}

fn put_blocks(database: &mut impl Database, blocks: &[NoteBlock]) -> Result<(), StoreError> {
    match blocks {
        [] => Ok(()),
        [note_block] => put_block(database, note_block),
        several => put_blocks_in_one_statement(database, several),
    }
}

fn remove_block(database: &mut impl Database, block: BlockId) -> Result<(), StoreError> {
    database.run(
        "DELETE FROM blocks WHERE id = :id",
        &[(":id", id_value(block.id()))],
    )?;
    Ok(())
}

fn remove_note(database: &mut impl Database, note: NoteId) -> Result<(), StoreError> {
    database.run(
        "DELETE FROM notes WHERE id = :id",
        &[(":id", id_value(note.id()))],
    )?;
    Ok(())
}

fn save_heights(
    database: &mut impl Database,
    save: &Save,
    environment_row: Option<i64>,
) -> Result<(), StoreError> {
    let Some(environment_row) = environment_row else {
        return Ok(());
    };
    for note_height in &save.note_heights {
        database.run(
            "INSERT OR REPLACE INTO note_heights (note_row, environment_row, height) \
             VALUES ((SELECT note_row FROM notes WHERE id = :note_id), :environment_row, :height)",
            &[
                (":note_id", id_value(note_height.note.id())),
                (":environment_row", Value::Integer(environment_row)),
                (":height", number_value(note_height.height)),
            ],
        )?;
    }
    Ok(())
}

fn save_viewport_anchor(
    database: &mut impl Database,
    anchor: &ViewportAnchorToSave,
    environment_row: Option<i64>,
) -> Result<(), StoreError> {
    let measured = environment_row.zip(anchor.height_above_in_note);
    database.run(
        "INSERT OR REPLACE INTO saved_viewport_anchors \
         (notebook_row, block_row, distance_below_viewport_top, height_above_in_note, environment_row) \
         VALUES ((SELECT notebook_row FROM notebooks WHERE id = :notebook_id), \
         (SELECT block_row FROM blocks WHERE id = :block_id), :distance, :height_above, :environment_row)",
        &[
            (":notebook_id", id_value(anchor.notebook.id())),
            (":block_id", id_value(anchor.block.id())),
            (":distance", number_value(anchor.distance_below_viewport_top)),
            (":height_above", measured.map_or(Value::Null, |(_, height)| number_value(height))),
            (":environment_row", measured.map_or(Value::Null, |(row, _)| Value::Integer(row))),
        ],
    )?;
    Ok(())
}
