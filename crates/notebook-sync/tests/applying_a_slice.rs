use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, NoteToPut, NotebookToPut, PartTransaction, RemoteChange,
    RemoteChangeReceipt, RemoteItem, Save, StorageAnswer, StorageRequest, StoreError,
};
use notebook_sync::{
    Agreed, PartWorkAnswer, ReadRecord, ReceiptRecord, RecordToRead, SYNC_FILE_PART, SyncPartWork,
    SyncReceipt, payload,
};
use sync_protocol::{Cursor, Generation, Sequence, Version};

use crate::opened_library::stored_cursor;
use crate::support::{Asker, ScratchLibrary};

const CREATED: i64 = 1_763_500_000_000;

fn id(kind: u8, number: u8) -> Id {
    Id::new(
        Time::from_unix_millis(CREATED),
        [kind, number, 0, 0, 0, 0, 0, 0, 0, 0],
    )
}

fn block(text: &str) -> NoteBlock {
    NoteBlock {
        note: NoteId::new(id(2, 1)),
        block: Block::new(BlockParts {
            id: BlockId::new(id(3, 1)),
            order_key: OrderKey::between(None, None),
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
    }
}

fn block_id() -> ContentId {
    ContentId::Block(BlockId::new(id(3, 1)))
}

const fn cursor() -> Cursor {
    Cursor {
        generation: Generation::SMALLEST,
        seq: Sequence::new(12).expect("a sequence"),
        floor: Sequence::SMALLEST,
    }
}

fn library_of_one_block() -> (Asker, ScratchLibrary) {
    let library = ScratchLibrary::new();
    let mut asker = Asker::start(vec![SYNC_FILE_PART]);
    assert_eq!(asker.open(&library.path()), Ok(StorageAnswer::Opened));
    let save = Save {
        notebooks: vec![NotebookToPut {
            id: NotebookId::new(id(1, 1)),
            name: "Journal".to_owned(),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: NoteId::new(id(2, 1)),
            notebook: NotebookId::new(id(1, 1)),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        blocks: vec![block("as typed here")],
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
    (asker, library)
}

fn read_block(asker: &Asker) -> ReadRecord {
    let record = RecordToRead {
        id: block_id(),
        server_place: None,
        server_parent: None,
        deleted_on_server: false,
    };
    let read = asker
        .in_part_work(move |transaction| SyncPartWork::ReadForMerge(vec![record]).run(transaction));
    match read {
        Ok(PartWorkAnswer::ForMerge(mut reading)) => reading.records.remove(0),
        other => panic!("expected the block read for a merge, but got {other:?}"),
    }
}

fn the_other_devices_change(read_change_number: Option<ChangeNumber>) -> (RemoteItem, SyncReceipt) {
    let arriving = block("from the other device");
    let item = RemoteItem {
        id: block_id(),
        value: Some(Content::Block(arriving.clone())),
        read_change_number,
        stays_queued: false,
        written_with_next: false,
    };
    let receipt = SyncReceipt {
        records: vec![(
            block_id(),
            ReceiptRecord::Agreed(Agreed {
                version: Version::new(7),
                base: payload(&Content::Block(arriving)),
            }),
        )],
        cursor: Some(cursor()),
    };
    (item, receipt)
}

struct CrashesBeforeCommitting(SyncReceipt);

impl RemoteChangeReceipt for CrashesBeforeCommitting {
    fn run(
        &mut self,
        transaction: &mut PartTransaction<'_>,
        written: &[ContentId],
    ) -> Result<(), StoreError> {
        self.0.run(transaction, written)?;
        Err(StoreError::BadRow("the device crashed".to_owned()))
    }
}

#[test]
fn a_remote_change_and_the_engines_bases_and_cursor_are_written_together() {
    let (mut asker, _library) = library_of_one_block();
    let read = read_block(&asker);
    let (item, receipt) = the_other_devices_change(read.stored.change_number);
    let answer = asker.ask(StorageRequest::ApplyRemoteChange(Box::new(RemoteChange {
        items: vec![item],
        receipt: Box::new(receipt),
    })));
    assert!(
        matches!(answer, Ok(StorageAnswer::RemoteChangeWritten(written)) if written.refused.is_empty())
    );
    let read = read_block(&asker);
    assert_eq!(
        read.stored.content,
        Some(Content::Block(block("from the other device")))
    );
    assert_eq!(read.stored.change_number, None);
    assert_eq!(
        read.agreed,
        Some(Agreed {
            version: Version::new(7),
            base: vec![
                1, 1, 154, 152, 202, 131, 0, 114, 1, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 128,
                21, 0, 0, 0, 102, 114, 111, 109, 32, 116, 104, 101, 32, 111, 116, 104, 101, 114,
                32, 100, 101, 118, 105, 99, 101, 0, 0, 0, 0,
            ],
        })
    );
    assert_eq!(stored_cursor(asker.part_work()), Some(cursor()));
    asker.close();
}

#[test]
fn a_crash_between_a_remote_changes_write_and_its_bases_leaves_neither() {
    let (mut asker, _library) = library_of_one_block();
    let before = read_block(&asker);
    let (item, receipt) = the_other_devices_change(before.stored.change_number);
    let answer = asker.ask(StorageRequest::ApplyRemoteChange(Box::new(RemoteChange {
        items: vec![item],
        receipt: Box::new(CrashesBeforeCommitting(receipt)),
    })));
    assert_eq!(
        answer,
        Err(StoreError::BadRow("the device crashed".to_owned()))
    );
    assert_eq!(read_block(&asker), before);
    assert_eq!(before.agreed, None);
    assert_eq!(stored_cursor(asker.part_work()), None);
    asker.close();
}

#[test]
fn a_refused_item_has_no_base_written_and_keeps_the_cursor_back() {
    let (mut asker, _library) = library_of_one_block();
    let read_before_a_save_here = read_block(&asker).stored.change_number;
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(Save {
            blocks: vec![block("typed again here")],
            ..Save::default()
        }))),
        Ok(StorageAnswer::Saved)
    );
    let (item, receipt) = the_other_devices_change(read_before_a_save_here);
    let answer = asker.ask(StorageRequest::ApplyRemoteChange(Box::new(RemoteChange {
        items: vec![item],
        receipt: Box::new(receipt),
    })));
    assert!(
        matches!(answer, Ok(StorageAnswer::RemoteChangeWritten(written)) if written.refused == [block_id()])
    );
    let read = read_block(&asker);
    assert_eq!(
        read.stored.content,
        Some(Content::Block(block("typed again here")))
    );
    assert_eq!(read.agreed, None);
    assert_eq!(stored_cursor(asker.part_work()), None);
    asker.close();
}
