use notebook_model::{FIRST_NOTEBOOK_NAME, NoteId, NotebookId};
use notebook_store::{ChangeNumber, ContentId, PartTransaction, StoreError, SyncedNotebook};

use crate::sync_tables::read_agreed;

/// The device's untouched starter notebook, if the file holds one: its only notebook, named
/// [`FIRST_NOTEBOOK_NAME`], with every note in it blank and no synced setting of its own.
pub fn untouched_starter_notebook(
    transaction: &mut PartTransaction<'_>,
) -> Result<Option<NotebookId>, StoreError> {
    let notebooks = transaction.read_notebooks()?;
    let [starter] = notebooks.as_slice() else {
        return Ok(None);
    };
    if !is_named_and_set_as_made(starter) {
        return Ok(None);
    }
    for note in transaction.read_notebook_notes(starter.notebook.id)? {
        if !note_is_blank(transaction, note)? {
            return Ok(None);
        }
    }
    Ok(Some(starter.notebook.id))
}

/// What dropping the starter notebook `starter` removes, now that the library joined is known to hold a notebook:
/// each block, note and the notebook, blocks first, each with its change number. Nothing when the starter notebook
/// was written in, renamed or given a synced setting since the device joined, or is a record the server holds.
pub fn starter_notebook_to_drop(
    transaction: &mut PartTransaction<'_>,
    starter: NotebookId,
) -> Result<Vec<(ContentId, Option<ChangeNumber>)>, StoreError> {
    let notebooks = transaction.read_notebooks()?;
    let still_untouched = notebooks
        .iter()
        .any(|held| held.notebook.id == starter && is_named_and_set_as_made(held));
    if !still_untouched || on_the_server(transaction, ContentId::Notebook(starter))? {
        return Ok(Vec::new());
    }
    let mut blocks = Vec::new();
    let mut notes = Vec::new();
    for note in transaction.read_notebook_notes(starter)? {
        if !note_is_blank(transaction, note)? || on_the_server(transaction, ContentId::Note(note))?
        {
            return Ok(Vec::new());
        }
        for block in transaction.read_note_blocks(note)? {
            blocks.push(ContentId::Block(block.id()));
        }
        notes.push(ContentId::Note(note));
    }
    let mut removed = Vec::new();
    for id in blocks
        .into_iter()
        .chain(notes)
        .chain([ContentId::Notebook(starter)])
    {
        let change_number = transaction.read_content(id)?.change_number;
        removed.push((id, change_number));
    }
    Ok(removed)
}

fn is_named_and_set_as_made(synced: &SyncedNotebook) -> bool {
    synced.notebook.name == FIRST_NOTEBOOK_NAME && synced.settings.entries().is_empty()
}

fn note_is_blank(transaction: &mut PartTransaction<'_>, note: NoteId) -> Result<bool, StoreError> {
    Ok(transaction
        .read_note_blocks(note)?
        .iter()
        .all(|block| block.text().is_empty()))
}

fn on_the_server(transaction: &mut PartTransaction<'_>, id: ContentId) -> Result<bool, StoreError> {
    Ok(read_agreed(transaction, id)?.is_some_and(|agreed| agreed.version.is_some()))
}
