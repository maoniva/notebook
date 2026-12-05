use notebook_model::{Block, BlockId, BlockParts, Indent, Kind, NoteBlock, NoteId, OrderKey};
use notebook_store::{Content, ContentId, RemoteItem};

use crate::part_work::{MergeReading, NoteLosingBlocks, ReceiptRecord};

pub fn give_empty_blocks(items: &mut Vec<(RemoteItem, ReceiptRecord)>, reading: &MergeReading) {
    for losing in &reading.notes_losing_blocks {
        if left_with_no_block(items, reading, losing) {
            give_empty_block(items, reading, losing);
        }
    }
}

fn left_with_no_block(
    items: &[(RemoteItem, ReceiptRecord)],
    reading: &MergeReading,
    losing: &NoteLosingBlocks,
) -> bool {
    let note = losing.note;
    let note_stays = items.iter().all(|(item, _)| {
        item.id != ContentId::Note(note)
            || matches!(&item.value, Some(Content::Note(kept)) if kept.deleted.is_none())
    });
    let block_comes = items.iter().any(
        |(item, _)| matches!(&item.value, Some(Content::Block(arriving)) if arriving.note == note),
    );
    let every_block_leaves = losing.blocks.iter().all(|block| {
        items
            .iter()
            .any(|(item, _)| item.id == ContentId::Block(*block) && leaves(item, reading, note))
    });
    note_stays && !block_comes && every_block_leaves
}

fn leaves(item: &RemoteItem, reading: &MergeReading, note: NoteId) -> bool {
    let stored_in_note = reading.records.iter().any(|read| {
        read.id == item.id
            && matches!(&read.stored.content, Some(Content::Block(stored)) if stored.note == note)
    });
    let written_in_note =
        matches!(&item.value, Some(Content::Block(written)) if written.note == note);
    stored_in_note && !written_in_note
}

fn give_empty_block(
    items: &mut Vec<(RemoteItem, ReceiptRecord)>,
    reading: &MergeReading,
    losing: &NoteLosingBlocks,
) {
    let block = empty_body_block(losing.note);
    let id = ContentId::Block(block.block.id());
    if let Some((leaving, _)) = items.iter_mut().find(|(item, _)| item.id == id) {
        leaving.value = Some(Content::Block(block));
        leaving.stays_queued = true;
        return;
    }
    let paired = (0..items.len()).find(|&index| {
        leaves(&items[index].0, reading, losing.note)
            && !items[index].0.written_with_next
            && (index == 0 || !items[index - 1].0.written_with_next)
    });
    let given = RemoteItem::alone(
        id,
        Some(Content::Block(block)),
        losing.given_block_change_number,
        true,
    );
    let Some(paired) = paired else {
        items.push((given, ReceiptRecord::Unchanged));
        return;
    };
    items[paired].0.written_with_next = true;
    items.insert(paired + 1, (given, ReceiptRecord::Unchanged));
}

fn empty_body_block(note: NoteId) -> NoteBlock {
    NoteBlock {
        note,
        block: Block::new(BlockParts {
            id: BlockId::new(note.id()),
            order_key: OrderKey::between(None, None),
            kind: Kind::Body,
            indent: Indent::new(0).expect("0 is an indent"),
            text: String::new(),
            spans: Vec::new(),
        })
        .expect("an empty body block is a block"),
    }
}
