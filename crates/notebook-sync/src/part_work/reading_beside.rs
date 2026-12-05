use notebook_store::{Content, ContentId, PartTransaction, StoreError, StoredContent};

use super::{MergeReading, ReadRecord, RecordToRead};
use crate::payloads::content_from_payload;
use crate::sync_tables::{parent_of, read_agreed, read_agreed_children};

fn read_related(
    transaction: &mut PartTransaction<'_>,
    reading: &mut MergeReading,
    id: ContentId,
) -> Result<(), StoreError> {
    if reading.related.iter().any(|related| related.id == id) {
        return Ok(());
    }
    let stored = transaction.read_content(id)?;
    let agreed = read_agreed(transaction, id)?;
    reading.related.push(ReadRecord { id, stored, agreed });
    Ok(())
}

pub(super) fn read_beside(
    transaction: &mut PartTransaction<'_>,
    reading: &mut MergeReading,
    record: &RecordToRead,
    stored: &StoredContent,
) -> Result<(), StoreError> {
    match (record.id, &stored.content, record.deleted_on_server) {
        (ContentId::Block(_), Some(Content::Block(note_block)), true) => {
            read_related(transaction, reading, ContentId::Note(note_block.note))?;
        }
        (ContentId::Block(_), _, false) => {
            if let Some(note) = record.server_parent {
                read_related(transaction, reading, note)?;
                read_beside_a_note_deleted_here(transaction, reading, note)?;
            }
        }
        (ContentId::Note(note), Some(_), true) => {
            for block in transaction.read_note_blocks(note)? {
                read_related(transaction, reading, ContentId::Block(block.id()))?;
            }
        }
        (ContentId::Notebook(notebook), Some(_), true) => {
            if transaction.read_notebook_holds_notes(notebook)? {
                reading.notebooks_holding_notes.push(notebook);
            }
        }
        (ContentId::Note(_), None, false) if stored.change_number.is_some() => {
            if let Some(notebook) = record.server_parent {
                read_related(transaction, reading, notebook)?;
            }
            for (block, _) in read_agreed_children(transaction, record.id, None, u32::MAX)? {
                read_related(transaction, reading, block)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn read_beside_a_note_deleted_here(
    transaction: &mut PartTransaction<'_>,
    reading: &mut MergeReading,
    note: ContentId,
) -> Result<(), StoreError> {
    let agreed = (reading.related.iter())
        .find(|related| related.id == note)
        .filter(|related| {
            related.stored.content.is_none() && related.stored.change_number.is_some()
        })
        .and_then(|related| related.agreed.clone());
    let Some(agreed) = agreed else {
        return Ok(());
    };
    let notebook = content_from_payload(note, &agreed.base)
        .ok()
        .and_then(|content| parent_of(&content));
    if let Some(notebook) = notebook {
        read_related(transaction, reading, notebook)?;
    }
    for (block, _) in read_agreed_children(transaction, note, None, u32::MAX)? {
        read_related(transaction, reading, block)?;
    }
    Ok(())
}
