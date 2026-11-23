use notebook_model::{NoteOrder, NotebookId};

use crate::database::{Database, Value};
use crate::error::StoreError;
use crate::requests::SavedChoices;
use crate::rows::{id_value, integer, number_value, optional_id};

/// What the person chose in the sidebars on this device, or `None` when they never changed any of it.
pub fn read_choices(database: &mut impl Database) -> Result<Option<SavedChoices>, StoreError> {
    let rows = database.run(
        "SELECT c.dates_read_as_relative, n.id, c.note_order FROM saved_choices AS c \
         LEFT JOIN notebooks AS n ON n.notebook_row = c.current_notebook_row WHERE c.only_row = 1",
        &[],
    )?;
    rows.first()
        .map(|row| {
            Ok(SavedChoices {
                dates_read_as_relative: integer(row, 0)? == 1,
                current_notebook: optional_id(row, 1)?.map(NotebookId::new),
                note_order: NoteOrder::from_stored_number(integer(row, 2)?).unwrap_or_default(),
            })
        })
        .transpose()
}

/// Saves `choices` in place of those saved before, keeping the columns of the row that `choices` does not carry.
pub fn save_choices(database: &mut impl Database, choices: SavedChoices) -> Result<(), StoreError> {
    let current = choices
        .current_notebook
        .map_or(Value::Null, |notebook| id_value(notebook.id()));
    database.run(
        "INSERT INTO saved_choices (only_row, note_order, current_notebook_row, dates_read_as_relative) \
         VALUES (1, :note_order, (SELECT notebook_row FROM notebooks WHERE id = :current_notebook), \
             :dates_read_as_relative) \
         ON CONFLICT (only_row) DO UPDATE SET dates_read_as_relative = excluded.dates_read_as_relative, \
             current_notebook_row = excluded.current_notebook_row, note_order = excluded.note_order",
        &[
            (
                ":dates_read_as_relative",
                number_value(choices.dates_read_as_relative),
            ),
            (":current_notebook", current),
            (":note_order", number_value(choices.note_order.stored_number())),
        ],
    )?;
    Ok(())
}
