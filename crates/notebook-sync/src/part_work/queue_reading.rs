use notebook_store::{ChangeNumber, ContentId, PartTransaction, StoreError};

use super::QueuedRecord;
use crate::payloads::content_from_payload;
use crate::sync_tables::{Agreed, parent_of, read_agreed, read_agreed_children};

pub fn read_queued_records(
    transaction: &mut PartTransaction<'_>,
    after: ChangeNumber,
    count: u32,
) -> Result<Vec<QueuedRecord>, StoreError> {
    let changes = transaction.read_change_queue(after, count)?;
    let mut queued = Vec::with_capacity(changes.len());
    for change in changes {
        let agreed = read_agreed(transaction, change.id)?;
        let held_back = match (&change.content, &agreed) {
            (None, Some(agreed)) => deletion_held_back(transaction, change.id, agreed)?,
            _ => false,
        };
        queued.push(QueuedRecord {
            change,
            agreed,
            held_back,
            sent_unchanged: false,
        });
    }
    Ok(queued)
}

fn deletion_held_back(
    transaction: &mut PartTransaction<'_>,
    id: ContentId,
    agreed: &Agreed,
) -> Result<bool, StoreError> {
    if let ContentId::Notebook(_) = id {
        return Ok(!read_agreed_children(transaction, id, None, 1)?.is_empty());
    }
    let Some(parent) = content_from_payload(id, &agreed.base)
        .ok()
        .and_then(|content| parent_of(&content))
        .filter(|parent| matches!(parent, ContentId::Note(_)))
    else {
        return Ok(false);
    };
    Ok(transaction.read_content(parent)?.content.is_none()
        && read_agreed(transaction, parent)?.is_some())
}
