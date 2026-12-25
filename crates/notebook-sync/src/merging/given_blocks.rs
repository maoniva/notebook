use notebook_model::{Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, OrderKey};
use notebook_store::{Content, ContentId, RemoteItem};

use crate::part_work::{MergeReading, NoteLosingBlocks, ReceiptRecord};

pub fn give_empty_blocks(
    items: &mut Vec<(RemoteItem, ReceiptRecord)>,
    reading: &MergeReading,
    random: &mut dyn FnMut() -> [u8; 12],
) {
    for losing in &reading.notes_losing_blocks {
        if left_with_no_block(items, reading, losing) {
            give_empty_block(items, reading, losing, random);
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
    random: &mut dyn FnMut() -> [u8; 12],
) {
    let note = losing.note;
    let id_of_note = BlockId::new(note.id());
    let id = ContentId::Block(id_of_note);
    if let Some((removal, _)) = items
        .iter_mut()
        .find(|(item, _)| item.id == id && item.value.is_none() && leaves(item, reading, note))
    {
        removal.value = Some(Content::Block(empty_body_block(note, id_of_note)));
        removal.stays_queued = true;
        return;
    }
    let Some(leaving) = items
        .iter()
        .position(|(item, _)| leaves(item, reading, note))
    else {
        return;
    };
    let id_taken =
        losing.given_block_id_in_another_note || items.iter().any(|(item, _)| item.id == id);
    let mut given = if id_taken {
        let random = random();
        let id_random: [u8; 10] = random[..10].try_into().unwrap_or_default();
        let block_id = BlockId::new(Id::new(note.id().time(), id_random));
        RemoteItem::alone(
            ContentId::Block(block_id),
            Some(Content::Block(empty_body_block(note, block_id))),
            None,
            true,
        )
    } else {
        RemoteItem::alone(
            id,
            Some(Content::Block(empty_body_block(note, id_of_note))),
            losing.given_block_change_number,
            true,
        )
    };
    given.written_with_next = items[leaving].0.written_with_next;
    items[leaving].0.written_with_next = true;
    items.insert(leaving + 1, (given, ReceiptRecord::Unchanged));
}

fn empty_body_block(note: NoteId, id: BlockId) -> NoteBlock {
    NoteBlock {
        note,
        block: Block::new(BlockParts {
            id,
            order_key: OrderKey::between(None, None),
            kind: Kind::Body,
            indent: Indent::new(0).expect("0 is an indent"),
            text: String::new(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("an empty body block is a block"),
    }
}
