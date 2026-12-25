use std::time::{Duration, Instant};

use host_test::TestKeyStore;
use notebook_app::{KeyStoreServices, key_store_answer};
use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    NoteToPut, NotebookToPut, RequestNumber, Save, Storage, StorageAnswer, StorageRequest,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{SLICE_RECORDS, SYNC_FILE_PART};
use notebook_sync_contract::{SyncEngine, ToApp, ToEngine};
use notebook_test_support::sync_harness::{
    AppSide, DeviceEngine, HarnessServer, RoundEnd, sync_library_file,
};
use notebook_test_support::{ScratchFolder, make_library_file};

const CREATED: i64 = 1_763_500_000_000;
const BLOCKS_PULLED: u8 = 200;

fn id(kind: u8, number: u8) -> Id {
    Id::new(
        Time::from_unix_millis(CREATED),
        [kind, number, 0, 0, 0, 0, 0, 0, 0, 0],
    )
}

fn note_of_blocks(notebook: u8, note: u8, texts: &[String]) -> Save {
    let note_id = NoteId::new(id(2, note));
    let mut order_key: Option<OrderKey> = None;
    let blocks = texts
        .iter()
        .zip(0_u8..)
        .map(|(text, number)| {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            NoteBlock {
                note: note_id,
                block: Block::new(BlockParts {
                    id: BlockId::new(Id::new(
                        Time::from_unix_millis(CREATED),
                        [3, note, 0, number, 0, 0, 0, 0, 0, 0],
                    )),
                    order_key: key,
                    kind: Kind::Body,
                    indent: Indent::new(0).expect("an indent"),
                    text: text.clone(),
                    spans: Vec::new(),
                    sources: Vec::new(),
                    annotations: Vec::new(),
                })
                .expect("a block"),
            }
        })
        .collect();
    Save {
        notebooks: vec![NotebookToPut {
            id: NotebookId::new(id(1, notebook)),
            name: format!("Notebook {notebook}"),
            created: Time::from_unix_millis(CREATED),
        }],
        notes: vec![NoteToPut {
            id: note_id,
            notebook: NotebookId::new(id(1, notebook)),
            created: Time::from_unix_millis(CREATED),
            modified: Time::from_unix_millis(CREATED),
            written: None,
            deleted: None,
        }],
        blocks,
        ..Save::default()
    }
}

struct InterfaceThread {
    storage: Storage,
    next_request: u64,
    key_store: TestKeyStore,
}

impl InterfaceThread {
    fn send(&mut self, request: StorageRequest) -> RequestNumber {
        let number = RequestNumber(self.next_request);
        self.next_request += 1;
        self.storage
            .send(number, request)
            .expect("the storage thread runs");
        number
    }

    fn wait(&self) -> (RequestNumber, StorageAnswer) {
        let reply = self
            .storage
            .wait_for_reply()
            .expect("the storage thread replies");
        (reply.request_number, reply.answer.expect("storage answers"))
    }
}

struct Typing {
    times: u32,
    texts: Vec<String>,
}

struct SliceAndSave {
    items: usize,
    replies_before_the_save: Vec<RequestNumber>,
    save_waited: Duration,
}

#[test]
fn a_save_that_comes_due_while_a_large_remote_change_is_applied_waits_behind_one_slice_at_most() {
    let mut server = HarnessServer::default();
    let folder = ScratchFolder::new("tests/saving-while-a-pull-is-applied").expect("a folder");
    let texts: Vec<String> = (0..BLOCKS_PULLED)
        .map(|number| format!("Block {number}"))
        .collect();
    let pushed_library = folder.path().join("a.sqlite");
    make_library_file(note_of_blocks(1, 1, &texts), &pushed_library).expect("A's library");
    let mut a_keys = TestKeyStore::default();
    sync_library_file(&pushed_library, &mut a_keys, server.contract(), 1)
        .expect("A starts a library and pushes its library");

    let typed_library = folder.path().join("b.sqlite");
    let typed_here = vec!["typed".to_owned(), "on".to_owned(), "B".to_owned()];
    make_library_file(note_of_blocks(2, 2, &typed_here), &typed_library).expect("B's library");
    let (storage, part_work) =
        start_storage_thread_with_file_parts(vec![SYNC_FILE_PART]).expect("B's storage thread");
    let mut interface = InterfaceThread {
        storage,
        next_request: 1,
        key_store: a_keys.another_device(),
    };
    interface.send(StorageRequest::Open(typed_library));
    interface.wait();
    let (mut engine, end) = DeviceEngine::new(part_work, 2);
    end.send(ToEngine::Foreground).expect("the engine takes it");

    let mut seen: Vec<SliceAndSave> = Vec::new();
    let mut typing = Typing {
        times: 0,
        texts: typed_here,
    };
    let mut take_in = || {
        take_in_remote_changes(&end, &mut interface, &mut seen, &mut typing);
    };
    let done = engine
        .run_round(
            server.contract(),
            &mut AppSide::Woken(&mut take_in),
            RoundEnd::AtRest,
        )
        .expect("B's round");

    let pulled = usize::from(BLOCKS_PULLED) + 2;
    assert_eq!(done.remote_changes.iter().sum::<usize>(), pulled);
    assert_eq!(done.remote_changes.len(), pulled.div_ceil(SLICE_RECORDS));
    for slice in &seen {
        assert!(
            slice.items <= SLICE_RECORDS,
            "a remote change of {} items",
            slice.items
        );
        assert_eq!(
            slice.replies_before_the_save.len(),
            1,
            "the save waited behind {} writes",
            slice.replies_before_the_save.len()
        );
    }
    let slowest = seen.iter().map(|slice| slice.save_waited).max();
    eprintln!("the slowest save behind a slice waited {slowest:?}");
}

fn take_in_remote_changes(
    end: &SyncEngine,
    interface: &mut InterfaceThread,
    seen: &mut Vec<SliceAndSave>,
    typing: &mut Typing,
) {
    while let Some(message) = end.try_receive() {
        let (change, remote_change) = match message {
            ToApp::RemoteChange {
                change,
                remote_change,
            } => (change, remote_change),
            ToApp::AskKeyStore(request) => {
                let service = KeyStoreServices::of_tests().service_request(request);
                end.send(ToEngine::KeyStoreAnswered(key_store_answer(
                    interface.key_store.answer(service),
                )))
                .expect("the engine takes it");
                continue;
            }
            ToApp::Status(_) => continue,
        };
        let items = remote_change.items.len();
        interface.send(StorageRequest::ApplyRemoteChange(Box::new(remote_change)));
        typing.times += 1;
        let texts: Vec<String> = typing
            .texts
            .iter()
            .map(|text| format!("{text} {}", typing.times))
            .collect();
        let save = note_of_blocks(2, 2, &texts);
        let started = Instant::now();
        let save_number = interface.send(StorageRequest::Save(Box::new(Save {
            blocks: save.blocks,
            ..Save::default()
        })));
        let mut replies_before_the_save = Vec::new();
        let mut refused = Vec::new();
        loop {
            let (number, answer) = interface.wait();
            if number == save_number {
                break;
            }
            if let StorageAnswer::RemoteChangeWritten(written) = answer {
                refused = written.refused;
            }
            replies_before_the_save.push(number);
        }
        seen.push(SliceAndSave {
            items,
            replies_before_the_save,
            save_waited: started.elapsed(),
        });
        end.send(ToEngine::ChangeApplied { change, refused })
            .expect("the engine takes it");
    }
}
