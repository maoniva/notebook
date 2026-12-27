use notebook_store::{Content, ContentId, PartTransaction, StoreError};
use sync_protocol::Version;

use super::{BESIDE_TOMBSTONE_RECORDS, PartWorkAnswer};
use crate::sync_tables::{read_agreed_children, write_tombstone_version, write_version};

pub fn queue_beside_tombstone(
    transaction: &mut PartTransaction<'_>,
    record: ContentId,
    version: Version,
    after: Option<ContentId>,
) -> Result<PartWorkAnswer, StoreError> {
    let mut beside = Vec::new();
    let mut last = None;
    match transaction.read_content(record)?.content {
        Some(Content::Block(note_block)) => beside.push(ContentId::Note(note_block.note)),
        Some(Content::Note(note)) => {
            if after.is_none() {
                beside.push(ContentId::Notebook(note.notebook));
            }
            let room = BESIDE_TOMBSTONE_RECORDS - u32::try_from(beside.len()).unwrap_or(0);
            let blocks = read_agreed_children(transaction, record, after, room)?;
            last = blocks
                .last()
                .map(|(block, _)| *block)
                .filter(|_| blocks.len() == room as usize);
            beside.extend(blocks.into_iter().map(|(block, _)| block));
        }
        Some(Content::Notebook(_) | Content::LibrarySettings(_) | Content::IgnoredWords(_))
        | None => {}
    }
    let mut queued = Vec::new();
    for id in beside {
        if transaction.read_content(id)?.content.is_some() {
            transaction.queue_change(id)?;
            write_version(transaction, id, None)?;
            queued.push(id);
        }
    }
    if last.is_none() {
        write_tombstone_version(transaction, record, version)?;
    }
    Ok(PartWorkAnswer::QueuedBeside { queued, last })
}
