use notebook_model::{
    Block, DeviceSettingRow, DeviceSettingWrite, KeptOnDeviceWrite, NoteBlock, NotebookId,
    OrderKey, SettingValue, SettingWrites, SettingsHolder, Time,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, MeasuredEnvironment, NoteHeight, NotebookToPut,
    PartTransaction, QueuedChange, Save, StorageAnswer, StorageRequest, StoreError, StoredContent,
    SyncedNotebook, ViewportAnchorToSave,
};

use crate::support::{
    Asker, CREATED, ENVIRONMENT, block_id, fixed_id, note_blocks, note_id, note_to_put,
    notebook_id, notebook_save, notebook_to_put, without_settings,
};

fn saved(asker: &mut Asker, save: Save) {
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

fn whole_queue(asker: &Asker) -> Vec<QueuedChange> {
    asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 1000))
        .expect("the change queue is read")
}

fn queued(asker: &Asker) -> Vec<(ContentId, i64)> {
    whole_queue(asker)
        .into_iter()
        .map(|change| (change.id, change.change_number.0))
        .collect()
}

fn settle_everything(asker: &Asker) {
    for change in whole_queue(asker) {
        let settled = asker
            .in_part_work(move |transaction| {
                transaction.settle_change(change.id, change.change_number)
            })
            .expect("the change is settled");
        assert!(settled);
    }
    assert_eq!(queued(asker), []);
}

fn notebook(number: u32) -> ContentId {
    ContentId::Notebook(if number == 0 {
        notebook_id()
    } else {
        NotebookId::new(fixed_id(1, number))
    })
}

fn note(number: u32) -> ContentId {
    ContentId::Note(note_id(number))
}

fn block(number: u32) -> ContentId {
    ContentId::Block(block_id(number))
}

fn library_of_two_notes_of_two_blocks_with_nothing_queued() -> Asker {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(2, 2));
    settle_everything(&asker);
    asker
}

#[test]
fn a_new_library_queues_nothing() {
    let asker = Asker::open_new();
    assert_eq!(whole_queue(&asker), []);
}

#[test]
fn a_save_queues_each_notebook_note_and_block_it_puts_with_what_is_stored() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(1, 2));
    let blocks = note_blocks(0, &["note 0 block 0", "note 0 block 1"], 0);
    assert_eq!(
        whole_queue(&asker),
        [
            QueuedChange {
                id: notebook(0),
                change_number: ChangeNumber(1),
                content: Some(Content::Notebook(without_settings(notebook_to_put()))),
            },
            QueuedChange {
                id: note(0),
                change_number: ChangeNumber(2),
                content: Some(Content::Note(note_to_put(0))),
            },
            QueuedChange {
                id: block(0),
                change_number: ChangeNumber(3),
                content: Some(Content::Block(blocks[0].clone())),
            },
            QueuedChange {
                id: block(1),
                change_number: ChangeNumber(4),
                content: Some(Content::Block(blocks[1].clone())),
            },
        ]
    );
}

#[test]
fn a_put_that_changes_nothing_queues_nothing() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    saved(&mut asker, notebook_save(2, 2));
    assert_eq!(queued(&asker), []);
    let mut changed = note_blocks(1, &["note 1 block 0", "changed"], 2);
    changed.remove(0);
    saved(
        &mut asker,
        Save {
            blocks: changed,
            ..Save::default()
        },
    );
    assert_eq!(queued(&asker), [(block(3), 8)]);
}

#[test]
fn what_a_device_keeps_for_itself_queues_nothing() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    saved(
        &mut asker,
        Save {
            environment: Some(MeasuredEnvironment {
                environment: ENVIRONMENT,
                used_at: Time::from_unix_millis(CREATED + 5000),
            }),
            note_heights: vec![NoteHeight {
                note: note_id(0),
                height: 120,
            }],
            viewport_anchor: Some(ViewportAnchorToSave {
                notebook: notebook_id(),
                block: block_id(1),
                distance_below_viewport_top: 4,
                height_above_in_note: Some(30),
            }),
            settings: SettingWrites {
                device: vec![DeviceSettingWrite::Put(DeviceSettingRow {
                    holder: SettingsHolder::Library,
                    setting: "text_size".to_owned(),
                    value: SettingValue::Number(19),
                })],
                kept_on_device: vec![KeptOnDeviceWrite {
                    setting: "text_size".to_owned(),
                    kept: true,
                }],
                ..SettingWrites::default()
            },
            ..Save::default()
        },
    );
    assert_eq!(queued(&asker), []);
}

#[test]
fn changing_removing_and_moving_blocks_queues_each_block_and_not_its_note() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let first_key = note_blocks(0, &["x"], 0)[0].block.order_key().clone();
    let mut parts = note_blocks(0, &["note 1 block 1"], 3)[0]
        .block
        .clone()
        .into_parts();
    parts.order_key = OrderKey::between(None, Some(&first_key));
    let moved = NoteBlock {
        note: note_id(0),
        block: Block::new(parts).expect("a block"),
    };
    saved(
        &mut asker,
        Save {
            blocks: vec![moved],
            blocks_to_remove: vec![block_id(0)],
            ..Save::default()
        },
    );
    assert_eq!(queued(&asker), [(block(0), 8), (block(3), 10)]);
}

#[test]
fn changing_a_notes_dates_and_its_notebook_queues_the_note() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let other = NotebookToPut {
        id: NotebookId::new(fixed_id(1, 1)),
        name: "Work".to_owned(),
        created: Time::from_unix_millis(CREATED + 50),
    };
    let mut written = note_to_put(0);
    written.written = Some(20_779);
    let mut deleted = note_to_put(1);
    deleted.deleted = Some(Time::from_unix_millis(CREATED + 7000));
    deleted.notebook = other.id;
    saved(
        &mut asker,
        Save {
            notebooks: vec![other],
            notes: vec![written, deleted],
            ..Save::default()
        },
    );
    assert_eq!(
        queued(&asker),
        [(notebook(1), 8), (note(0), 9), (note(1), 10)]
    );
    settle_everything(&asker);
    let mut modified = note_to_put(0);
    modified.written = Some(20_779);
    modified.modified = Time::from_unix_millis(CREATED + 9000);
    saved(
        &mut asker,
        Save {
            notes: vec![modified],
            ..Save::default()
        },
    );
    assert_eq!(queued(&asker), [(note(0), 11)]);
}

#[test]
fn renaming_a_notebook_queues_it() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let mut renamed = notebook_to_put();
    renamed.name = "Diary".to_owned();
    saved(
        &mut asker,
        Save {
            notebooks: vec![renamed],
            ..Save::default()
        },
    );
    assert_eq!(queued(&asker), [(notebook(0), 8)]);
}

#[test]
fn removing_a_note_queues_it_and_its_blocks_with_nothing_stored() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    saved(
        &mut asker,
        Save {
            notes_to_remove: vec![note_id(1)],
            ..Save::default()
        },
    );
    let mut queue: Vec<(ContentId, bool)> = whole_queue(&asker)
        .iter()
        .map(|change| (change.id, change.content.is_some()))
        .collect();
    queue.sort_unstable();
    assert_eq!(
        queue,
        [(note(1), false), (block(2), false), (block(3), false)]
    );
    let numbers: Vec<i64> = queued(&asker).iter().map(|(_, number)| *number).collect();
    assert_eq!(numbers, [8, 9, 10]);
}

#[test]
fn removing_a_notebook_queues_it_its_notes_and_their_blocks() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    saved(
        &mut asker,
        Save {
            notebooks_to_remove: vec![notebook_id()],
            ..Save::default()
        },
    );
    let mut ids: Vec<ContentId> = queued(&asker).into_iter().map(|(id, _)| id).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            notebook(0),
            note(0),
            note(1),
            block(0),
            block(1),
            block(2),
            block(3)
        ]
    );
}

#[test]
fn a_row_changed_after_it_was_read_stays_queued_when_the_read_number_is_settled() {
    let mut asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    let mut renamed = notebook_to_put();
    renamed.name = "Diary".to_owned();
    saved(
        &mut asker,
        Save {
            notebooks: vec![renamed.clone()],
            ..Save::default()
        },
    );
    let read = whole_queue(&asker);
    assert_eq!(read[0].change_number, ChangeNumber(8));
    renamed.name = "Days".to_owned();
    saved(
        &mut asker,
        Save {
            notebooks: vec![renamed.clone()],
            ..Save::default()
        },
    );
    let settled = asker
        .in_part_work(|transaction| transaction.settle_change(notebook(0), ChangeNumber(8)))
        .expect("settled");
    assert!(!settled);
    assert_eq!(
        whole_queue(&asker),
        [QueuedChange {
            id: notebook(0),
            change_number: ChangeNumber(9),
            content: Some(Content::Notebook(without_settings(renamed))),
        }]
    );
    let settled = asker
        .in_part_work(|transaction| transaction.settle_change(notebook(0), ChangeNumber(9)))
        .expect("settled");
    assert!(settled);
    assert_eq!(queued(&asker), []);
}

#[test]
fn the_queue_is_read_after_a_change_number_oldest_first_a_count_at_a_time() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(2, 2));
    let page = asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(3), 2))
        .expect("read");
    let numbered: Vec<(ContentId, i64)> = page
        .into_iter()
        .map(|change| (change.id, change.change_number.0))
        .collect();
    assert_eq!(numbered, [(block(0), 4), (block(1), 5)]);
}

#[test]
fn queuing_everything_queues_notebooks_then_notes_then_blocks() {
    let asker = library_of_two_notes_of_two_blocks_with_nothing_queued();
    asker
        .in_part_work(|transaction: &mut PartTransaction<'_>| transaction.queue_everything())
        .expect("everything is queued");
    assert_eq!(
        queued(&asker),
        [
            (notebook(0), 8),
            (note(0), 9),
            (note(1), 10),
            (block(0), 11),
            (block(1), 12),
            (block(2), 13),
            (block(3), 14)
        ]
    );
}

#[test]
fn part_work_that_fails_leaves_the_file_as_it_was() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(1, 1));
    let failed = asker.in_part_work(|transaction| {
        assert!(transaction.settle_change(notebook(0), ChangeNumber(1))?);
        Err::<(), _>(StoreError::UnknownNote)
    });
    assert_eq!(failed, Err(StoreError::UnknownNote));
    assert_eq!(
        queued(&asker),
        [(notebook(0), 1), (note(0), 2), (block(0), 3)]
    );
}

#[test]
fn part_work_before_a_library_is_open_is_refused() {
    let asker = Asker::start();
    let refused =
        asker.in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 1));
    assert_eq!(refused, Err(StoreError::NotOpen));
}

#[test]
fn part_work_runs_between_requests_in_the_order_they_arrived() {
    let mut asker = Asker::open_new();
    let before =
        asker.send_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 10));
    saved(&mut asker, notebook_save(1, 1));
    assert_eq!(before.recv().expect("answered"), Ok(Vec::new()));
    assert_eq!(queued(&asker).len(), 3);
}

#[test]
fn content_is_read_by_id_with_its_change_number_while_queued() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(1, 2));
    let read = |content: ContentId| {
        asker
            .in_part_work(move |transaction| transaction.read_content(content))
            .expect("read")
    };
    assert_eq!(
        read(note(0)),
        StoredContent {
            content: Some(Content::Note(note_to_put(0))),
            change_number: Some(ChangeNumber(2)),
        }
    );
    assert_eq!(
        read(block(1)),
        StoredContent {
            content: Some(Content::Block(
                note_blocks(0, &["note 0 block 0", "note 0 block 1"], 0)[1].clone()
            )),
            change_number: Some(ChangeNumber(4)),
        }
    );
    settle_everything(&asker);
    assert_eq!(
        read(notebook(0)),
        StoredContent {
            content: Some(Content::Notebook(without_settings(notebook_to_put()))),
            change_number: None,
        }
    );
    assert_eq!(
        read(note(7)),
        StoredContent {
            content: None,
            change_number: None,
        }
    );
}

#[test]
fn a_notes_blocks_are_read_in_order_and_by_order_key() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(2, 3));
    let blocks = note_blocks(
        1,
        &["note 1 block 0", "note 1 block 1", "note 1 block 2"],
        3,
    );
    let in_order = asker
        .in_part_work(|transaction| transaction.read_note_blocks(note_id(1)))
        .expect("read");
    let expected: Vec<Block> = blocks
        .iter()
        .map(|note_block| note_block.block.clone())
        .collect();
    assert_eq!(in_order, expected);
    let key = blocks[2].block.order_key().clone();
    let at_key = asker
        .in_part_work(move |transaction| transaction.read_block_at_order_key(note_id(1), &key))
        .expect("read");
    assert_eq!(at_key, Some(blocks[2].block.clone()));
    let key = OrderKey::between(Some(blocks[2].block.order_key()), None);
    let at_key = asker
        .in_part_work(move |transaction| transaction.read_block_at_order_key(note_id(1), &key))
        .expect("read");
    assert_eq!(at_key, None);
}

#[test]
fn the_order_key_after_a_key_and_every_notebook_are_read_in_part_work() {
    let mut asker = Asker::open_new();
    saved(&mut asker, notebook_save(2, 3));
    let blocks = note_blocks(
        1,
        &["note 1 block 0", "note 1 block 1", "note 1 block 2"],
        3,
    );
    let key = blocks[0].block.order_key().clone();
    let after = asker
        .in_part_work(move |transaction| transaction.read_order_key_after(note_id(1), &key))
        .expect("read");
    assert_eq!(after, Some(blocks[1].block.order_key().clone()));
    let key = blocks[2].block.order_key().clone();
    let after = asker
        .in_part_work(move |transaction| transaction.read_order_key_after(note_id(1), &key))
        .expect("read");
    assert_eq!(after, None);
    let notebooks = asker.in_part_work(every_notebook).expect("read");
    assert_eq!(notebooks, vec![without_settings(notebook_to_put())]);
}

fn every_notebook(
    transaction: &mut PartTransaction<'_>,
) -> Result<Vec<SyncedNotebook>, StoreError> {
    transaction.read_notebooks()
}

#[test]
fn a_notebook_holds_notes_while_it_has_a_note_in_it_or_in_recently_deleted() {
    let mut asker = Asker::open_new();
    let mut written = notebook_save(2, 1);
    for number in [1, 2] {
        written.notebooks.push(NotebookToPut {
            id: NotebookId::new(fixed_id(1, number)),
            name: format!("Notebook {number}"),
            created: Time::from_unix_millis(CREATED),
        });
    }
    written.notes[1].notebook = NotebookId::new(fixed_id(1, 1));
    written.notes[1].deleted = Some(Time::from_unix_millis(CREATED + 5000));
    saved(&mut asker, written);
    let holds_notes = |number: u32| {
        let notebook = if number == 0 {
            notebook_id()
        } else {
            NotebookId::new(fixed_id(1, number))
        };
        asker
            .in_part_work(move |transaction| transaction.read_notebook_holds_notes(notebook))
            .expect("read")
    };
    let with_a_note_in_it = holds_notes(0);
    let with_its_only_note_in_recently_deleted = holds_notes(1);
    let with_no_note = holds_notes(2);
    assert_eq!(
        [
            with_a_note_in_it,
            with_its_only_note_in_recently_deleted,
            with_no_note
        ],
        [true, true, false]
    );
}
