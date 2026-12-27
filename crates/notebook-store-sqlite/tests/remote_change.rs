use std::sync::{Arc, Mutex};

use notebook_model::{Block, BlockId, NoteBlock, NoteId, NoteOrder};
use notebook_store::storage_link;
use notebook_store::{
    ChangeNumber, Content, ContentId, NoteSummary, NoteToPut, PartTransaction, RemoteChange,
    RemoteChangeReceipt, RemoteChangeWritten, RemoteItem, Save, SearchRequest, StorageAnswer,
    StorageRequest, StoreError, StoredContent, StoredNote,
};

use crate::block_writing_statements::{BlockWrites, BlockWritingStatements};

use crate::support::{
    Asker, CREATED, ScratchLibrary, block_id, new_library, note_blocks, note_id, note_to_put,
    notebook_id, notebook_save, without_settings,
};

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
    write_two_notes_of_two_blocks_and_settle_them(&mut asker);
    asker
}

fn write_two_notes_of_two_blocks_and_settle_them(asker: &mut Asker) {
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
        written_with_next: false,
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
                written_with_next: false,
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

fn library_counting_block_writes() -> (Asker, BlockWrites, ScratchLibrary) {
    let library = new_library();
    let block_writes = BlockWrites::default();
    let (storage, server) = storage_link();
    let part_work = server.part_work_sender();
    let counted = block_writes.clone();
    std::thread::spawn(move || {
        server.serve(move |path, _file_access| BlockWritingStatements::open(path, counted.clone()));
    });
    let mut asker = Asker::over(storage, part_work);
    assert_eq!(
        asker.ask(StorageRequest::Open(library.to_path_buf())),
        Ok(StorageAnswer::Opened)
    );
    write_two_notes_of_two_blocks_and_settle_them(&mut asker);
    (asker, block_writes, library)
}

fn four_changed_blocks() -> Vec<NoteBlock> {
    (0..4)
        .map(|number| {
            block_with_text(
                number / 2,
                number,
                &format!("block {number} from the other device"),
            )
        })
        .collect()
}

#[test]
fn a_slice_of_block_puts_is_written_by_one_statement_in_its_order() {
    let (mut asker, block_writes, _library) = library_counting_block_writes();
    let before = block_writes.count();
    let items: Vec<RemoteItem> = four_changed_blocks()
        .into_iter()
        .map(|note_block| block_item(note_block, None))
        .collect();
    let (answer, seen) = apply(&mut asker, items.clone(), false);
    assert_eq!(block_writes.count() - before, 1);
    let written = written(answer);
    assert_eq!(written.refused, []);
    assert_eq!(written.written, items);
    assert_eq!(
        seen,
        [(0..4)
            .map(|number| ContentId::Block(block_id(number)))
            .collect::<Vec<_>>()]
    );
    for note_block in four_changed_blocks() {
        let id = ContentId::Block(note_block.block.id());
        assert_eq!(
            stored(&asker, id),
            StoredContent {
                content: Some(Content::Block(note_block)),
                change_number: None,
            }
        );
    }
}

#[test]
fn a_slice_with_one_block_whose_change_number_moved_writes_the_rest_by_one_statement() {
    let (mut asker, block_writes, _library) = library_counting_block_writes();
    let read_before_the_save = stored(&asker, ContentId::Block(block_id(1))).change_number;
    let saved_here = block_with_text(0, 1, "typed on this device");
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(Save {
            blocks: vec![saved_here.clone()],
            ..Save::default()
        }))),
        Ok(StorageAnswer::Saved)
    );
    let before = block_writes.count();
    let items: Vec<RemoteItem> = four_changed_blocks()
        .into_iter()
        .map(|note_block| {
            let read = (note_block.block.id() == block_id(1))
                .then_some(read_before_the_save)
                .flatten();
            block_item(note_block, read)
        })
        .collect();
    let (answer, _) = apply(&mut asker, items, false);
    assert_eq!(block_writes.count() - before, 1);
    let written = written(answer);
    assert_eq!(written.refused, [ContentId::Block(block_id(1))]);
    assert_eq!(
        written
            .written
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [0, 2, 3].map(|number| ContentId::Block(block_id(number)))
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(1))).content,
        Some(Content::Block(saved_here))
    );
}

fn the_block_at_block_0s_place() -> NoteBlock {
    note_blocks(0, &["new block at block 0's key"], 40).remove(0)
}

fn slice_with_one_block_that_breaks_a_rule(blocks: &[NoteBlock], written_numbers: [u32; 3]) {
    let (mut asker, block_writes, _library) = library_counting_block_writes();
    let before = block_writes.count();
    let items: Vec<RemoteItem> = blocks
        .iter()
        .cloned()
        .map(|note_block| block_item(note_block, None))
        .collect();
    let (answer, _) = apply(&mut asker, items, false);
    let the_run_then_each_of_its_four_blocks = 5;
    assert_eq!(
        block_writes.count() - before,
        the_run_then_each_of_its_four_blocks
    );
    let written = written(answer);
    assert_eq!(written.refused, [ContentId::Block(block_id(40))]);
    assert_eq!(
        written
            .written
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        written_numbers.map(|number| ContentId::Block(block_id(number)))
    );
    for note_block in blocks {
        if note_block.block.id() != block_id(40) {
            assert_eq!(
                stored(&asker, ContentId::Block(note_block.block.id())).content,
                Some(Content::Block(note_block.clone()))
            );
        }
    }
}

#[test]
fn a_slice_with_one_block_that_breaks_a_rule_is_written_again_one_block_at_a_time() {
    let mut blocks = four_changed_blocks();
    blocks[1] = the_block_at_block_0s_place();
    slice_with_one_block_that_breaks_a_rule(&blocks, [0, 2, 3]);
}

#[test]
fn a_slice_whose_first_block_breaks_a_rule_is_written_again_one_block_at_a_time() {
    let mut blocks = four_changed_blocks();
    blocks[0] = the_block_at_block_0s_place();
    slice_with_one_block_that_breaks_a_rule(&blocks, [1, 2, 3]);
}

fn kept_beside(note_block: NoteBlock) -> RemoteItem {
    RemoteItem {
        stays_queued: true,
        written_with_next: true,
        ..block_item(note_block, None)
    }
}

#[test]
fn a_block_kept_beside_whose_place_another_block_holds_is_refused_with_the_block_after_it() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let at_block_0s_place = note_blocks(0, &["kept from this device"], 40).remove(0);
    let from_the_other_device = block_with_text(0, 0, "from the other device");
    let (answer, seen) = apply(
        &mut asker,
        vec![
            kept_beside(at_block_0s_place),
            block_item(from_the_other_device, None),
        ],
        false,
    );
    let written = written(answer);
    assert_eq!(
        written.refused,
        [
            ContentId::Block(block_id(40)),
            ContentId::Block(block_id(0))
        ]
    );
    assert_eq!(seen, [Vec::<ContentId>::new()]);
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))).content,
        Some(Content::Block(
            note_blocks(0, &["note 0 block 0"], 0).remove(0)
        ))
    );
    assert_eq!(stored(&asker, ContentId::Block(block_id(40))).content, None);
}

#[test]
fn a_block_kept_beside_is_refused_when_the_change_number_of_the_block_after_it_moved() {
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
    let at_a_free_place = note_blocks(0, &["", "", "kept from this device"], 40).remove(2);
    let from_the_other_device = block_with_text(0, 0, "from the other device");
    let (answer, _) = apply(
        &mut asker,
        vec![
            kept_beside(at_a_free_place),
            block_item(from_the_other_device, read_before_the_save),
        ],
        false,
    );
    assert_eq!(
        written(answer).refused,
        [
            ContentId::Block(block_id(42)),
            ContentId::Block(block_id(0))
        ]
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))).content,
        Some(Content::Block(saved_here))
    );
    assert_eq!(stored(&asker, ContentId::Block(block_id(42))).content, None);
}

#[test]
fn a_run_of_three_items_each_written_with_the_next_is_refused_whole_when_its_last_is_refused() {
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
    let block_1_before = stored(&asker, ContentId::Block(block_id(1)));
    let at_a_free_place = note_blocks(0, &["", "", "kept from this device"], 40).remove(2);
    let (answer, seen) = apply(
        &mut asker,
        vec![
            kept_beside(at_a_free_place),
            kept_beside(block_with_text(0, 1, "second of the run")),
            block_item(
                block_with_text(0, 0, "from the other device"),
                read_before_the_save,
            ),
        ],
        false,
    );
    assert_eq!(
        written(answer).refused,
        [
            ContentId::Block(block_id(42)),
            ContentId::Block(block_id(1)),
            ContentId::Block(block_id(0))
        ]
    );
    assert_eq!(seen, [Vec::<ContentId>::new()]);
    assert_eq!(stored(&asker, ContentId::Block(block_id(42))).content, None);
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(1))),
        block_1_before
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))).content,
        Some(Content::Block(saved_here))
    );
}

#[test]
fn a_block_kept_beside_and_the_block_after_it_are_written_together() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let at_a_free_place = note_blocks(0, &["", "", "kept from this device"], 40).remove(2);
    let from_the_other_device = block_with_text(0, 0, "from the other device");
    let (answer, seen) = apply(
        &mut asker,
        vec![
            kept_beside(at_a_free_place.clone()),
            block_item(from_the_other_device.clone(), None),
        ],
        false,
    );
    assert_eq!(written(answer).refused, []);
    assert_eq!(
        seen,
        [vec![
            ContentId::Block(block_id(42)),
            ContentId::Block(block_id(0))
        ]]
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(42))).content,
        Some(Content::Block(at_a_free_place))
    );
    assert_eq!(
        stored(&asker, ContentId::Block(block_id(0))).content,
        Some(Content::Block(from_the_other_device))
    );
}

#[test]
fn a_notebook_from_the_other_device_is_stored_with_its_name_and_its_created() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let notebook = notebook_store::NotebookToPut {
        id: notebook_id(),
        name: "Renamed elsewhere".to_owned(),
        created: notebook_model::Time::from_unix_millis(CREATED - 60_000),
    };
    let item = RemoteItem {
        id: ContentId::Notebook(notebook.id),
        value: Some(Content::Notebook(without_settings(notebook.clone()))),
        read_change_number: None,
        stays_queued: false,
        written_with_next: false,
    };
    let (answer, _) = apply(&mut asker, vec![item], false);
    assert_eq!(written(answer).refused, []);
    assert_eq!(
        stored(&asker, ContentId::Notebook(notebook.id)),
        StoredContent {
            content: Some(Content::Notebook(without_settings(notebook))),
            change_number: None,
        }
    );
}

#[test]
fn an_item_to_be_written_with_the_next_that_comes_last_refuses_the_whole_change() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let before = stored(&asker, ContentId::Block(block_id(0)));
    let changed = block_with_text(0, 0, "written alone");
    let lone = RemoteItem {
        written_with_next: true,
        ..block_item(changed, None)
    };
    let (answer, seen) = apply(&mut asker, vec![lone], false);
    assert_eq!(
        answer,
        Err(StoreError::UnpairedRemoteItem(ContentId::Block(block_id(
            0
        ))))
    );
    assert_eq!(seen, Vec::<Vec<ContentId>>::new());
    assert_eq!(stored(&asker, ContentId::Block(block_id(0))), before);
}

fn found(asker: &mut Asker, text: &str) -> Vec<(NoteId, BlockId)> {
    let request = SearchRequest {
        text: text.to_owned(),
        notebook: notebook_id(),
        note_order: NoteOrder::Created,
    };
    match asker.ask(StorageRequest::Search(request)) {
        Ok(StorageAnswer::SearchHits(hits)) => {
            hits.into_iter().map(|hit| (hit.note, hit.block)).collect()
        }
        other => panic!("the search answers with hits, not {other:?}"),
    }
}

#[test]
fn a_search_finds_the_text_a_remote_change_wrote_and_not_the_text_it_replaced_or_removed() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let items = vec![
        block_item(block_with_text(0, 0, "zebra crossing"), None),
        block_item(block_with_text(0, 1, "yellow lantern"), None),
        RemoteItem::alone(
            ContentId::Note(note_id(1)),
            Some(Content::Note(note_to_put(1))),
            None,
            false,
        ),
        block_item(block_with_text(1, 2, "violet harbour"), None),
        RemoteItem::alone(ContentId::Block(block_id(3)), None, None, false),
    ];
    let (answer, _) = apply(&mut asker, items, false);
    assert_eq!(written(answer).refused, []);
    assert_eq!(found(&mut asker, "zebra"), [(note_id(0), block_id(0))]);
    assert_eq!(found(&mut asker, "lantern"), [(note_id(0), block_id(1))]);
    assert_eq!(found(&mut asker, "harbour"), [(note_id(1), block_id(2))]);
    assert_eq!(found(&mut asker, "block"), []);
    assert_eq!(found(&mut asker, "note 1 block 1"), []);
}

#[test]
fn a_notebook_s_removal_is_refused_while_the_notebook_holds_a_note_the_change_leaves() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let removal_of = |id| RemoteItem::alone(id, None, None, false);
    let notebook = ContentId::Notebook(notebook_id());
    let (answer, _) = apply(
        &mut asker,
        vec![
            removal_of(ContentId::Note(note_id(0))),
            removal_of(notebook),
        ],
        false,
    );
    assert_eq!(written(answer).refused, [notebook]);
    assert!(stored(&asker, notebook).content.is_some());
    assert!(
        stored(&asker, ContentId::Block(block_id(2)))
            .content
            .is_some()
    );

    let (answer, _) = apply(
        &mut asker,
        vec![
            removal_of(ContentId::Note(note_id(1))),
            removal_of(notebook),
        ],
        false,
    );
    assert_eq!(written(answer).refused, []);
    assert_eq!(stored(&asker, notebook).content, None);
}
