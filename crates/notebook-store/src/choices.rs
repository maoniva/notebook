use crate::database::Database;
use crate::error::StoreError;
use crate::requests::SavedChoices;
use crate::rows::{integer, number_value};

/// What the person chose in the sidebars on this device, or `None` when they never changed any of it.
pub fn read_choices(database: &mut impl Database) -> Result<Option<SavedChoices>, StoreError> {
    let rows = database.run(
        "SELECT dates_read_as_relative FROM saved_choices WHERE only_row = 1",
        &[],
    )?;
    rows.first()
        .map(|row| {
            Ok(SavedChoices {
                dates_read_as_relative: integer(row, 0)? == 1,
            })
        })
        .transpose()
}

/// Saves `choices` in place of those saved before, keeping the columns of the row that `choices` does not carry.
pub fn save_choices(
    database: &mut impl Database,
    choices: &SavedChoices,
) -> Result<(), StoreError> {
    database.run(
        "INSERT INTO saved_choices (only_row, note_order, current_notebook_row, dates_read_as_relative) \
         VALUES (1, 0, NULL, :dates_read_as_relative) \
         ON CONFLICT (only_row) DO UPDATE SET dates_read_as_relative = excluded.dates_read_as_relative",
        &[(
            ":dates_read_as_relative",
            number_value(choices.dates_read_as_relative),
        )],
    )?;
    Ok(())
}
