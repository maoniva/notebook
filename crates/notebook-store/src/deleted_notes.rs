use notebook_model::NotebookId;

use crate::database::Database;
use crate::error::StoreError;
use crate::library_file::in_read_transaction;
use crate::read::{NOTE_SUMMARY_COLUMNS, note_summary_from_row};
use crate::requests::DeletedNote;
use crate::rows::{id_value, time};

/// The notes of `notebook` in Recently Deleted, the one deleted longest ago first, in one transaction.
pub fn read_deleted_notes(
    database: &mut impl Database,
    notebook: NotebookId,
) -> Result<Vec<DeletedNote>, StoreError> {
    in_read_transaction(database, |database| {
        let rows = database.run(
            &format!(
                "SELECT {NOTE_SUMMARY_COLUMNS}, n.deleted \
                 FROM notes AS n LEFT JOIN note_heights AS h ON 0 \
                 WHERE n.notebook_row = (SELECT notebook_row FROM notebooks WHERE id = :notebook_id) \
                 AND n.deleted IS NOT NULL \
                 ORDER BY n.deleted, n.id"
            ),
            &[(":notebook_id", id_value(notebook.id()))],
        )?;
        rows.iter()
            .map(|row| {
                Ok(DeletedNote {
                    summary: note_summary_from_row(row)?,
                    deleted: time(row, DELETED_COLUMN)?,
                })
            })
            .collect()
    })
}

const DELETED_COLUMN: usize = 10;

