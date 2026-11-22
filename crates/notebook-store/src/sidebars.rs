use crate::database::Database;
use crate::error::StoreError;
use crate::requests::{SavedSidebar, SavedSidebars};
use crate::rows::{integer, number_value, whole_number};

const NOTES_SIDEBAR: i64 = 0;
const INFO_SIDEBAR: i64 = 1;

/// The sidebars as the device last had them: a row for each sidebar the person ever opened, closed or resized.
pub fn read_sidebars(database: &mut impl Database) -> Result<SavedSidebars, StoreError> {
    let rows = database.run("SELECT sidebar, width, open FROM saved_sidebars", &[])?;
    let mut sidebars = SavedSidebars::default();
    for row in &rows {
        let saved = SavedSidebar {
            width: whole_number(row, 1)?,
            open: integer(row, 2)? == 1,
        };
        match integer(row, 0)? {
            NOTES_SIDEBAR => sidebars.notes = Some(saved),
            _ => sidebars.info = Some(saved),
        }
    }
    Ok(sidebars)
}

/// Saves each sidebar `sidebars` carries in place of the one saved before.
pub fn save_sidebars(
    database: &mut impl Database,
    sidebars: &SavedSidebars,
) -> Result<(), StoreError> {
    for (sidebar, saved) in [
        (NOTES_SIDEBAR, sidebars.notes),
        (INFO_SIDEBAR, sidebars.info),
    ] {
        let Some(saved) = saved else {
            continue;
        };
        database.run(
            "INSERT OR REPLACE INTO saved_sidebars (sidebar, width, open) \
             VALUES (:sidebar, :width, :open)",
            &[
                (":sidebar", number_value(sidebar)),
                (":width", number_value(saved.width)),
                (":open", number_value(saved.open)),
            ],
        )?;
    }
    Ok(())
}
