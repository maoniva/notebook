use std::collections::BTreeSet;
use std::fmt;

use notebook_model::{NoteId, NotebookId, SettingsHolder, Time};

use crate::change_queue::{
    ChangeNumber, Content, ContentId, SyncedNotebook, change_number_of, forget_change, kind_and_id,
    notebook_holds_notes, queue_change,
};
use crate::database::{Database, DatabaseError};
use crate::error::StoreError;
use crate::gathered_blocks::put_blocks_in_one_statement;
use crate::ignored_words::write_ignored_words;
use crate::library_file::in_write_transaction;
use crate::part_work::PartTransaction;
use crate::read::{NOTE_SUMMARY_COLUMNS, note_summary_from_row, notebooks_by_name};
use crate::requests::{NoteSummary, NotebookSummary};
use crate::rows::{id, id_value, optional_integer};
use crate::save::{PUT_NOTEBOOK_WITH_CREATED, put_block, put_note, put_notebook_by};
use crate::settings::write_synced_settings;

/// One notebook, note or block, or the library's settings or ignored words, that another device changed, as a remote
/// change brings it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteItem {
    /// Which notebook, note or block, or the library's settings or ignored words.
    pub id: ContentId,
    /// The whole value to store, or `None` when it is removed. The synced settings it holds are written over those
    /// stored and the ignored words beside them, and none stored is removed.
    pub value: Option<Content>,
    /// Its change number in the change queue when the change was made, or `None` when it was not queued. Storage
    /// writes the item only while the number is still this one.
    pub read_change_number: Option<ChangeNumber>,
    /// Whether it is in the change queue once written, to be sent on, as when the value differs from what the
    /// other device has, or when the other device no longer has it at all. Storage queues it even when writing it
    /// changed nothing.
    pub stays_queued: bool,
    /// Whether it is written only together with the item after it, all or none of a run of items each written with the
    /// next: a block kept beside an overlapping edit, before the server's text of that block, so that the server's text
    /// never replaces this device's while this device's is refused; and a block that leaves a note, before the empty
    /// block the note is given, so that the note is never stored without a block. Every item but the last that drops a
    /// starter notebook is too, so that a starter notebook written in meanwhile stays whole.
    pub written_with_next: bool,
}

impl RemoteItem {
    /// An item written on its own, not only with the item after it.
    #[must_use]
    pub const fn alone(
        id: ContentId,
        value: Option<Content>,
        read_change_number: Option<ChangeNumber>,
        stays_queued: bool,
    ) -> Self {
        Self {
            id,
            value,
            read_change_number,
            stays_queued,
            written_with_next: false,
        }
    }
}

/// Work of the sync engine's that storage runs in the transaction that writes a remote change, after its items, told
/// which were written. An error rolls the whole transaction back, items and all.
pub trait RemoteChangeReceipt: Send {
    /// Does the work inside the transaction.
    ///
    /// # Errors
    ///
    /// Returns why the work failed, which rolls the transaction back.
    fn run(
        &mut self,
        transaction: &mut PartTransaction<'_>,
        written: &[ContentId],
    ) -> Result<(), StoreError>;
}

/// What another device changed, brought in by the sync engine: notebooks, notes, blocks and settings to write in one
/// transaction, and the engine's receipt, run in the same one.
pub struct RemoteChange {
    /// The items, in the order they are written.
    pub items: Vec<RemoteItem>,
    /// The engine's receipt.
    pub receipt: Box<dyn RemoteChangeReceipt>,
}

impl fmt::Debug for RemoteChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteChange")
            .field("items", &self.items)
            .finish_non_exhaustive()
    }
}

/// A note named by a remote change, as stored once it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredNote {
    /// The notebook it is in.
    pub notebook: NotebookId,
    /// Its summary, with no saved note height.
    pub summary: NoteSummary,
    /// When it was moved to Recently Deleted, or `None` for a note in its notebook.
    pub deleted: Option<Time>,
}

/// What storage did with a remote change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteChangeWritten {
    /// The items written, in order.
    pub written: Vec<RemoteItem>,
    /// The items refused, because their change number moved, because their write would break a rule of the tables, or
    /// because they remove a notebook that still holds a note.
    pub refused: Vec<ContentId>,
    /// Every note a written item names, or holds or held a block of, as stored now; `None` for one the library no
    /// longer holds.
    pub notes: Vec<(NoteId, Option<StoredNote>)>,
    /// Every notebook, as the launch read lists them, when an item was written.
    pub notebooks: Option<Vec<NotebookSummary>>,
}

/// Writes `change` in one transaction: each item whose change number is still the one read, refusing the rest, any
/// whose write breaks a rule of the tables, and the removal of a notebook that still holds a note, which would take the
/// note with it; then the receipt. A change whose last item is to be written with the next is refused whole, with
/// nothing written ([`StoreError::UnpairedRemoteItem`]).
pub fn write_remote_change(
    database: &mut impl Database,
    change: RemoteChange,
) -> Result<RemoteChangeWritten, StoreError> {
    let RemoteChange { items, mut receipt } = change;
    in_write_transaction(database, |database| {
        let mut written = Vec::new();
        let mut refused = Vec::new();
        let mut notes = BTreeSet::new();
        let mut items = items.into_iter().peekable();
        while let Some(item) = items.next() {
            notes.extend(notes_of(database, &item)?);
            if item.written_with_next {
                let mut together = vec![item];
                while let Some(last) = together.last().filter(|last| last.written_with_next) {
                    let next = items
                        .next()
                        .ok_or(StoreError::UnpairedRemoteItem(last.id))?;
                    notes.extend(notes_of(database, &next)?);
                    together.push(next);
                }
                write_together(database, together, &mut written, &mut refused)?;
                continue;
            }
            if !is_block_put(&item) {
                let _broken_rule = write_item(database, item, &mut written, &mut refused)?;
                continue;
            }
            let mut run = vec![item];
            while let Some(next) =
                items.next_if(|next| is_block_put(next) && !next.written_with_next)
            {
                notes.extend(notes_of(database, &next)?);
                run.push(next);
            }
            write_block_run(database, run, &mut written, &mut refused)?;
        }
        let written_ids: Vec<ContentId> = written.iter().map(|item| item.id).collect();
        receipt.run(&mut PartTransaction::new(database), &written_ids)?;
        let notes = if written.is_empty() {
            Vec::new()
        } else {
            notes
                .into_iter()
                .map(|note| Ok((note, read_stored_note(database, note)?)))
                .collect::<Result<_, StoreError>>()?
        };
        let notebooks = if written.is_empty() {
            None
        } else {
            Some(notebooks_by_name(database)?)
        };
        Ok(RemoteChangeWritten {
            written,
            refused,
            notes,
            notebooks,
        })
    })
}

fn notes_of(database: &mut impl Database, item: &RemoteItem) -> Result<Vec<NoteId>, StoreError> {
    let mut notes = Vec::new();
    match (&item.id, &item.value) {
        (ContentId::Note(note), _) => notes.push(*note),
        (ContentId::Block(block), value) => {
            if let Some(Content::Block(note_block)) = value {
                notes.push(note_block.note);
            }
            let rows = database.run(
                "SELECT n.id FROM blocks AS b JOIN notes AS n ON n.note_row = b.note_row WHERE b.id = :id",
                &[(":id", id_value(block.id()))],
            )?;
            if let Some(row) = rows.first() {
                notes.push(NoteId::new(id(row, 0)?));
            }
        }
        (ContentId::Notebook(_) | ContentId::LibrarySettings | ContentId::IgnoredWords, _) => {}
    }
    Ok(notes)
}

const fn is_block_put(item: &RemoteItem) -> bool {
    matches!(item.value, Some(Content::Block(_)))
}

fn write_block_run(
    database: &mut impl Database,
    run: Vec<RemoteItem>,
    written: &mut Vec<RemoteItem>,
    refused: &mut Vec<ContentId>,
) -> Result<(), StoreError> {
    let mut standing = Vec::new();
    for item in run {
        if change_number_of(database, item.id)? == item.read_change_number {
            standing.push(item);
        } else {
            refused.push(item.id);
        }
    }
    if standing.is_empty() {
        return Ok(());
    }
    database.run_batch("SAVEPOINT remote_blocks")?;
    let blocks = standing.iter().filter_map(|item| match &item.value {
        Some(Content::Block(note_block)) => Some(note_block),
        _ => None,
    });
    match put_blocks_in_one_statement(database, blocks) {
        Ok(()) => {}
        Err(StoreError::Database(error)) => {
            roll_back_a_broken_rule_else_answer_the_failure(database, "remote_blocks", error)?;
            for item in standing {
                let _broken_rule = write_item(database, item, written, refused)?;
            }
            return Ok(());
        }
        Err(other) => return Err(other),
    }
    for item in &standing {
        if item.stays_queued {
            queue_change(database, item.id)?;
        } else {
            forget_change(database, item.id)?;
        }
    }
    database.run_batch("RELEASE remote_blocks")?;
    written.extend(standing);
    Ok(())
}

fn write_together(
    database: &mut impl Database,
    together: Vec<RemoteItem>,
    written: &mut Vec<RemoteItem>,
    refused: &mut Vec<ContentId>,
) -> Result<(), StoreError> {
    let ids: Vec<ContentId> = together.iter().map(|item| item.id).collect();
    let mut together_written = Vec::new();
    let mut together_refused = Vec::new();
    let mut broken_rule = None;
    database.run_batch("SAVEPOINT remote_together")?;
    for item in together {
        let item_broken_rule =
            write_item(database, item, &mut together_written, &mut together_refused)?;
        broken_rule = broken_rule.or(item_broken_rule);
    }
    if together_refused.is_empty() {
        database.run_batch("RELEASE remote_together")?;
        written.extend(together_written);
        return Ok(());
    }
    let rolled_back = database.run_batch("ROLLBACK TO remote_together; RELEASE remote_together");
    if let Err(rollback_failure) = rolled_back {
        return Err(StoreError::Database(
            broken_rule.unwrap_or(rollback_failure),
        ));
    }
    refused.extend(ids);
    Ok(())
}

fn write_item(
    database: &mut impl Database,
    item: RemoteItem,
    written: &mut Vec<RemoteItem>,
    refused: &mut Vec<ContentId>,
) -> Result<Option<DatabaseError>, StoreError> {
    let takes_notes_with_it = match (item.id, &item.value) {
        (ContentId::Notebook(notebook), None) => notebook_holds_notes(database, notebook)?,
        _ => false,
    };
    if takes_notes_with_it || change_number_of(database, item.id)? != item.read_change_number {
        refused.push(item.id);
        return Ok(None);
    }
    database.run_batch("SAVEPOINT remote_item")?;
    let outcome = match &item.value {
        Some(Content::Notebook(notebook)) => put_synced_notebook(database, notebook),
        Some(Content::Note(note)) => put_note(database, note),
        Some(Content::Block(note_block)) => put_block(database, note_block),
        Some(Content::LibrarySettings(settings)) => {
            write_synced_settings(database, SettingsHolder::Library, settings)
        }
        Some(Content::IgnoredWords(ignored)) => write_ignored_words(database, ignored),
        None => remove(database, item.id),
    };
    match outcome {
        Ok(()) => {
            if item.stays_queued {
                queue_change(database, item.id)?;
            } else {
                forget_change(database, item.id)?;
            }
            database.run_batch("RELEASE remote_item")?;
            written.push(item);
            Ok(None)
        }
        Err(StoreError::Database(error)) => {
            roll_back_a_broken_rule_else_answer_the_failure(
                database,
                "remote_item",
                error.clone(),
            )?;
            refused.push(item.id);
            Ok(Some(error))
        }
        Err(other) => Err(other),
    }
}

fn put_synced_notebook(
    database: &mut impl Database,
    synced: &SyncedNotebook,
) -> Result<(), StoreError> {
    put_notebook_by(database, PUT_NOTEBOOK_WITH_CREATED, &synced.notebook)?;
    write_synced_settings(
        database,
        SettingsHolder::Notebook(synced.notebook.id),
        &synced.settings,
    )
}

fn roll_back_a_broken_rule_else_answer_the_failure(
    database: &mut impl Database,
    savepoint: &str,
    error: DatabaseError,
) -> Result<(), StoreError> {
    if !error.breaks_a_table_rule() {
        return Err(StoreError::Database(error));
    }
    database
        .run_batch(&format!("ROLLBACK TO {savepoint}; RELEASE {savepoint}"))
        .map_err(|_rollback_failure| StoreError::Database(error))
}

fn remove(database: &mut impl Database, content: ContentId) -> Result<(), StoreError> {
    let table = match content {
        ContentId::Notebook(_) => "notebooks",
        ContentId::Note(_) => "notes",
        ContentId::Block(_) => "blocks",
        ContentId::LibrarySettings | ContentId::IgnoredWords => return Ok(()),
    };
    let (_, id) = kind_and_id(content);
    database.run(
        &format!("DELETE FROM {table} WHERE id = :id"),
        &[(":id", id)],
    )?;
    Ok(())
}

fn read_stored_note(
    database: &mut impl Database,
    note: NoteId,
) -> Result<Option<StoredNote>, StoreError> {
    let rows = database.run(
        &format!(
            "SELECT {NOTE_SUMMARY_COLUMNS}, b.id, n.deleted \
             FROM notes AS n JOIN notebooks AS b ON b.notebook_row = n.notebook_row \
             LEFT JOIN note_heights AS h ON 0 WHERE n.id = :id"
        ),
        &[(":id", id_value(note.id()))],
    )?;
    rows.first()
        .map(|row| {
            Ok(StoredNote {
                summary: note_summary_from_row(row)?,
                notebook: NotebookId::new(id(row, NOTEBOOK_COLUMN)?),
                deleted: optional_integer(row, NOTEBOOK_COLUMN + 1)?.map(Time::from_unix_millis),
            })
        })
        .transpose()
}

const NOTEBOOK_COLUMN: usize = 10;
