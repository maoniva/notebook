use notebook_model::Time;

use crate::database::Database;
use crate::error::StoreError;
use crate::rows::{time, time_value};

/// When the app was last in use on this device, by the wall clock, or `None` when no save has said.
pub fn read_last_in_use(database: &mut impl Database) -> Result<Option<Time>, StoreError> {
    let rows = database.run(
        "SELECT last_in_use FROM saved_last_in_use WHERE only_row = 1",
        &[],
    )?;
    rows.first().map(|row| time(row, 0)).transpose()
}

/// Saves `last_in_use` in place of the time saved before.
pub fn save_last_in_use(database: &mut impl Database, last_in_use: Time) -> Result<(), StoreError> {
    database.run(
        "INSERT OR REPLACE INTO saved_last_in_use (only_row, last_in_use) VALUES (1, :last_in_use)",
        &[(":last_in_use", time_value(last_in_use))],
    )?;
    Ok(())
}
