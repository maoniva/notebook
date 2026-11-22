use crate::database::Database;
use crate::error::StoreError;
use crate::requests::{SavedSidebar, SavedSidebars};
use crate::rows::{integer, number_value, whole_number};

/// The sidebars as the device last had them, or `None` when the file holds none.
pub fn read_sidebars(database: &mut impl Database) -> Result<Option<SavedSidebars>, StoreError> {
    let rows = database.run(
        "SELECT notes_open, notes_width, info_open, info_width FROM saved_sidebars \
         WHERE only_row = 1",
        &[],
    )?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let sidebar = |open, width| -> Result<SavedSidebar, StoreError> {
        Ok(SavedSidebar {
            open: integer(row, open)? == 1,
            width: whole_number(row, width)?,
        })
    };
    Ok(Some(SavedSidebars {
        notes: sidebar(0, 1)?,
        info: sidebar(2, 3)?,
    }))
}

/// Saves `sidebars` in place of those saved before.
pub fn save_sidebars(
    database: &mut impl Database,
    sidebars: &SavedSidebars,
) -> Result<(), StoreError> {
    database.run(
        "INSERT OR REPLACE INTO saved_sidebars (only_row, notes_open, notes_width, info_open, info_width) \
         VALUES (1, :notes_open, :notes_width, :info_open, :info_width)",
        &[
            (":notes_open", number_value(sidebars.notes.open)),
            (":notes_width", number_value(sidebars.notes.width)),
            (":info_open", number_value(sidebars.info.open)),
            (":info_width", number_value(sidebars.info.width)),
        ],
    )?;
    Ok(())
}
