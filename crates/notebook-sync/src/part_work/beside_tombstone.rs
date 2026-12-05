use notebook_store::{Content, ContentId, PartTransaction, StoreError};

use super::{BESIDE_TOMBSTONE_RECORDS, PartWorkAnswer};
use crate::sync_tables::{empty_agreed_base, note_of, read_agreed_children};

pub fn queue_beside_tombstone(
    transaction: &mut PartTransaction<'_>,
    record: ContentId,
    after: Option<ContentId>,
) -> Result<PartWorkAnswer, StoreError> {
    let note = transaction
        .read_content(record)?
        .content
        .as_ref()
        .and_then(note_of);
    let mut queued = Vec::new();
    let Some(note) = note else {
        return Ok(PartWorkAnswer::QueuedBeside { queued, last: None });
    };
    let mut beside = Vec::new();
    if after.is_none() {
        if let Some(Content::Note(stored)) =
            transaction.read_content(ContentId::Note(note))?.content
        {
            beside.push(ContentId::Notebook(stored.notebook));
        }
        beside.push(ContentId::Note(note));
    }
    let blocks = read_agreed_children(
        transaction,
        ContentId::Note(note),
        after,
        BESIDE_TOMBSTONE_RECORDS,
    )?;
    let last = blocks
        .last()
        .map(|(block, _)| *block)
        .filter(|_| blocks.len() == BESIDE_TOMBSTONE_RECORDS as usize);
    beside.extend(blocks.into_iter().map(|(block, _)| block));
    for id in beside {
        if id != record && transaction.read_content(id)?.content.is_some() {
            transaction.queue_change(id)?;
            empty_agreed_base(transaction, id)?;
            queued.push(id);
        }
    }
    Ok(PartWorkAnswer::QueuedBeside { queued, last })
}
