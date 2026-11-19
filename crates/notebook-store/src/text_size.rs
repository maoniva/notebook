use crate::database::Database;
use crate::error::StoreError;
use crate::rows::{number_value, whole_number};

/// The text size the person chose on this device, or `None` when the file holds none.
pub fn read_text_size(database: &mut impl Database) -> Result<Option<u32>, StoreError> {
    let rows = database.run("SELECT text_size FROM saved_text_size", &[])?;
    rows.first().map(|row| whole_number(row, 0)).transpose()
}

/// Saves `text_size` in place of the one saved before.
pub fn save_text_size(database: &mut impl Database, text_size: u32) -> Result<(), StoreError> {
    database.run(
        "INSERT OR REPLACE INTO saved_text_size (only_row, text_size) VALUES (1, :text_size)",
        &[(":text_size", number_value(text_size))],
    )?;
    Ok(())
}
