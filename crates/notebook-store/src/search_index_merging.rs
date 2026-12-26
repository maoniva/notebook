use crate::database::Database;
use crate::error::StoreError;
use crate::requests::StorageRequest;
use crate::rows::integer;

const MERGE_4_PAGES: &str = "INSERT INTO block_search (block_search, rank) VALUES ('merge', 4)";
const CHANGES_OF_A_MERGE_WITH_NOTHING_TO_DO: i64 = 1;

/// Merges the search index's segments, of which every statement that writes blocks adds one, a few pages at a time.
///
/// The library file switches off FTS5's `automerge`, because it merges inside the write that adds a segment, so a
/// request the interface waits for would wait for it too. FTS5 still merges there once 16 segments of a size are left
/// unmerged.
#[derive(Debug, Default)]
pub struct SearchIndexMerging {
    may_have_something_to_merge: bool,
}

impl SearchIndexMerging {
    /// Takes in that `request` is about to be answered.
    pub fn take_in(&mut self, request: &StorageRequest) {
        self.may_have_something_to_merge |= may_write_blocks(request);
    }

    /// Merges a few pages, when a request may have added to the index since there was last nothing to merge. Says
    /// whether there may be more. After a failure there still may be.
    pub fn merge_some(&mut self, database: &mut impl Database) -> Result<bool, StoreError> {
        if self.may_have_something_to_merge {
            let before = changes_so_far(database)?;
            database.run(MERGE_4_PAGES, &[])?;
            let changes = changes_so_far(database)? - before;
            self.may_have_something_to_merge = changes > CHANGES_OF_A_MERGE_WITH_NOTHING_TO_DO;
        }
        Ok(self.may_have_something_to_merge)
    }
}

fn may_write_blocks(request: &StorageRequest) -> bool {
    match request {
        StorageRequest::Save(save) => {
            !(save.blocks.is_empty()
                && save.blocks_to_remove.is_empty()
                && save.notes_to_remove.is_empty()
                && save.notebooks_to_remove.is_empty())
        }
        StorageRequest::ApplyRemoteChange(_) => true,
        _ => false,
    }
}

fn changes_so_far(database: &mut impl Database) -> Result<i64, StoreError> {
    let rows = database.run("SELECT total_changes()", &[])?;
    rows.first()
        .ok_or_else(|| StoreError::BadRow("counting the changes returned no row".to_owned()))
        .and_then(|row| integer(row, 0))
}
