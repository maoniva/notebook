use std::sync::{Arc, Mutex};

use notebook_model::{Block, NoteBlock};
use notebook_store::{
    ChangeNumber, Content, ContentId, NoteSummary, NoteToPut, PartTransaction, RemoteChange,
    RemoteChangeReceipt, RemoteChangeWritten, RemoteItem, Save, StorageAnswer, StorageRequest,
    StoreError, StoredContent, StoredNote,
};

use crate::support::{Asker, CREATED, block_id, note_blocks, note_id, notebook_id, notebook_save};

#[derive(Clone, Default)]
struct WrittenSeen(Arc<Mutex<Vec<Vec<ContentId>>>>);

struct SeeingReceipt {
    seen: WrittenSeen,
    fails: bool,
}

impl RemoteChangeReceipt for SeeingReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        written: &[ContentId],
    ) -> Result<(), StoreError> {
        self.seen
            .0
            .lock()
            .expect("the receipts seen")
            .push(written.to_vec());
        if self.fails {
            Err(StoreError::BadRow("the receipt fails".to_owned()))
        } else {
            Ok(())
        }
    }
}

fn library_of_two_notes_of_two_blocks_with_nothing_queued() -> Asker {
    let mut asker = Asker::open_new();
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(2, 2)))),
        Ok(StorageAnswer::Saved)
    );
    asker
        .in_part_work(|transaction| {
            for change in transaction.read_change_queue(ChangeNumber(0), 100)? {
                transaction.settle_change(change.id, change.change_number)?;
            }
            Ok(())
        })
        .expect("the queue is settled");
    asker
}

fn stored(asker: &Asker, content: ContentId) -> StoredContent {
    asker
        .in_part_work(move |transaction| transaction.read_content(content))
        .expect("the content is read")
}

fn block_with_text(note: u32, number: u32, text: &str) -> NoteBlock {
    let mut note_block = note_blocks(note, &[text], number).remove(0);
    let order_key = match number {
        0 | 2 => note_block.block.order_key().clone(),
        _ => notebook_model::OrderKey::between(Some(note_block.block.order_key()), None),
    };
    note_block.block = Block::new(notebook_model::BlockParts {
        order_key,
        ..note_block.block.into_parts()
    })
    .expect("a block");
    note_block
}

const fn block_item(note_block: NoteBlock, read_change_number: Option<ChangeNumber>) -> RemoteItem {
    RemoteItem {
        id: ContentId::Block(note_block.block.id()),
        value: Some(Content::Block(note_block)),
        read_change_number,
        stays_queued: false,
    }
}

fn apply(
    asker: &mut Asker,
    items: Vec<RemoteItem>,
    fails: bool,
) -> (Result<StorageAnswer, StoreError>, Vec<Vec<ContentId>>) {
    let seen = WrittenSeen::default();
    let change = RemoteChange {
        items,
        receipt: Box::new(SeeingReceipt {
            seen: seen.clone(),
            fails,
        }),
    };
    let answer = asker.ask(StorageRequest::ApplyRemoteChange(Box::new(change)));
    let seen = seen.0.lock().expect("the receipts seen").clone();
    (answer, seen)
}

fn written(answer: Result<StorageAnswer, StoreError>) -> RemoteChangeWritten {
    match answer {
        Ok(StorageAnswer::RemoteChangeWritten(written)) => *written,
        other => panic!("expected a remote change written, but storage answered {other:?}"),
    }
}

#[test]
fn an_item_not_queued_is_written_and_left_unqueued_and_the_receipt_is_told() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let changed = block_with_text(0, 0, "from the other device");
    let (answer, seen) = apply(&mut asker, vec![block_item(changed.clone(), None)], false);
    let written = written(answer);
    assert_eq!(written.refused, []);
    assert_eq!(written.written, [block_item(changed.clone(), None)]);
    assert_eq!(seen, [vec![ContentId::Block(block_id(0))]]);
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))),
        StoredContent {
            content: Some(Content::Block(changed)),
            change_number: None,
        }
    );
}

#[test]
fn an_item_that_stays_queued_keeps_its_queue_row() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let changed = block_with_text(0, 0, "merged");
    let item = RemoteItem {
        stays_queued: true,
        ..block_item(changed, None)
    };
    let (answer, _) = apply(&mut asker, vec![item], false);
    assert_eq!(written(answer).refused, []);
    assert!(
        stored(&asker, ContentId::Block(block_id(0)))
            .change_number
            .is_some()
    );
}

#[test]
fn an_item_that_stays_queued_is_queued_though_it_is_what_is_stored() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let Some(Content::Block(unchanged)) = stored(&asker, ContentId::Block(block_id(1))).content
    else {
        panic!("the block is stored");
    };
    let item = RemoteItem {
        stays_queued: true,
        ..block_item(unchanged, None)
    };
    let (answer, _) = apply(&mut asker, vec![item], false);
    assert_eq!(written(answer).refused, []);
    assert!(
        stored(&asker, ContentId::Block(block_id(1)))
            .change_number
            .is_some()
    );
}

#[test]
fn an_item_whose_change_number_moved_is_refused_and_the_rest_written() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let read_before_the_save = stored(&asker, ContentId::Block(block_id(0))).change_number;
    let saved_here = block_with_text(0, 0, "typed on this device");
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(Save {
            blocks: vec![saved_here.clone()],
            ..Save::default()
        }))),
        Ok(StorageAnswer::Saved)
    );
    let refused_block = block_with_text(0, 0, "from the other device");
    let other_block = block_with_text(0, 1, "the other block from the other device");
    let (answer, seen) = apply(
        &mut asker,
        vec![
            block_item(refused_block, read_before_the_save),
            block_item(other_block.clone(), None),
        ],
        false,
    );
    let written = written(answer);
    assert_eq!(written.refused, [ContentId::Block(block_id(0))]);
    assert_eq!(seen, [vec![ContentId::Block(block_id(1))]]);
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))).content,
        Some(Content::Block(saved_here))
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(1))).content,
        Some(Content::Block(other_block))
    );
}

#[test]
fn a_block_whose_place_another_block_holds_or_whose_note_is_gone_is_refused() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let mut at_a_held_place = note_blocks(0, &["new block at block 0's key"], 40).remove(0);
    at_a_held_place.note = note_id(0);
    let mut in_a_missing_note = note_blocks(9, &["new block of a note never made"], 41).remove(0);
    in_a_missing_note.note = note_id(9);
    let (answer, seen) = apply(
        &mut asker,
        vec![
            block_item(at_a_held_place, None),
            block_item(in_a_missing_note, None),
        ],
        false,
    );
    let written = written(answer);
    assert_eq!(
        written.refused,
        [
            ContentId::Block(block_id(40)),
            ContentId::Block(block_id(41))
        ]
    );
    assert_eq!(seen, [Vec::<ContentId>::new()]);
    assert_eq!(written.notebooks, None);
}

#[test]
fn a_receipt_that_fails_leaves_none_of_the_items_written() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let changed = block_with_text(0, 0, "never stored");
    let (answer, _) = apply(&mut asker, vec![block_item(changed, None)], true);
    assert_eq!(
        answer,
        Err(StoreError::BadRow("the receipt fails".to_owned()))
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))),
        StoredContent {
            content: Some(Content::Block(
                note_blocks(0, &["note 0 block 0"], 0).remove(0)
            )),
            change_number: None,
        }
    );
}

#[test]
fn the_answer_gives_each_note_a_written_item_names_as_stored_now() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let new_note = NoteToPut {
        id: note_id(5),
        notebook: notebook_id(),
        created: notebook_model::Time::from_unix_millis(CREATED + 5),
        modified: notebook_model::Time::from_unix_millis(CREATED + 6),
        written: None,
        deleted: None,
    };
    let mut first_block = note_blocks(5, &["A new note"], 50).remove(0);
    first_block.note = note_id(5);
    let (answer, _) = apply(
        &mut asker,
        vec![
            RemoteItem {
                id: ContentId::Note(note_id(5)),
                value: Some(Content::Note(new_note)),
                read_change_number: None,
                stays_queued: false,
            },
            block_item(first_block, None),
        ],
        false,
    );
    let written = written(answer);
    assert_eq!(
        written.notes,
        [(
            note_id(5),
            Some(StoredNote {
                notebook: notebook_id(),
                summary: NoteSummary {
                    id: note_id(5),
                    created: new_note.created,
                    modified: new_note.modified,
                    written: None,
                    block_count: 1,
                    text_bytes: 10,
                    large_heading_count: 0,
                    small_heading_count: 0,
                    height: None,
                    preview: Some("A new note".to_owned()),
                },
                deleted: None,
            })
        )]
    );
    let notebooks = written.notebooks.expect("the notebooks are listed");
    assert_eq!(notebooks.len(), 1);
    assert_eq!(notebooks[0].note_count, 3);
}
