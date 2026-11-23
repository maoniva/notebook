use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    NotePart, NoteRequest, NoteToPut, NotebookToPut, RequestNumber, Save, Storage, StorageAnswer,
    StorageRequest, StoreError,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_contract::{KeyStoreAnswer, SyncEngine, SyncStatus, ToApp, ToEngine};
use notebook_sync_net::{DevelopmentAccess, SYNC_FILE_PART, SyncServerAddress, start_sync_thread};

const SCRATCH_FOLDER: &str = "/var/tmp/notebook-rust/tests/notebook-sync-net";
const CREATED: i64 = 1_763_500_000_000;
static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

/// How long a test waits for a device to reach what it expects.
pub const PATIENCE: Duration = Duration::from_secs(30);

fn id(kind: u8, number: u8) -> Id {
    Id::new(
        Time::from_unix_millis(CREATED),
        [kind, number, 0, 0, 0, 0, 0, 0, 0, 0],
    )
}

/// The one note both devices write in.
pub fn shared_note() -> NoteId {
    NoteId::new(id(2, 1))
}

/// A device on the test's side: its library file in a folder of its own, its storage thread, and its sync thread,
/// whose messages it takes in as the app would.
pub struct TestDevice {
    folder: PathBuf,
    storage: Storage,
    engine: SyncEngine,
    next_request: u64,
    /// The newest sync status the engine sent.
    pub status: Option<SyncStatus>,
}

impl TestDevice {
    /// A device with a new library file, syncing with the server at `address` with `access`, and in front.
    pub fn start(address: &str, access: &DevelopmentAccess) -> Self {
        let folder = Path::new(SCRATCH_FOLDER).join(format!(
            "{}-{}",
            std::process::id(),
            NEXT_FOLDER.fetch_add(1, Ordering::Relaxed)
        ));
        let _none_yet = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("the folder is made");
        let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])
            .expect("the storage thread starts");
        let engine = start_sync_thread(
            SyncServerAddress::parse(address).expect("an address"),
            access.sync_access(),
            part_work,
        )
        .expect("the sync thread starts");
        let mut device = Self {
            folder,
            storage,
            engine,
            next_request: 1,
            status: None,
        };
        let opened = device.ask(StorageRequest::Open(device.folder.join("library.sqlite")));
        assert_eq!(opened, StorageAnswer::Opened);
        device.tell(ToEngine::Foreground);
        device
    }

    fn ask(&mut self, request: StorageRequest) -> StorageAnswer {
        self.try_ask(request).expect("storage answers")
    }

    fn try_ask(&mut self, request: StorageRequest) -> Result<StorageAnswer, StoreError> {
        let number = RequestNumber(self.next_request);
        self.next_request += 1;
        self.storage
            .send(number, request)
            .expect("the storage thread is running");
        let reply = self
            .storage
            .wait_for_reply()
            .expect("the storage thread replies");
        reply.answer
    }

    /// Sends the engine a message of the sync contract.
    pub fn tell(&self, message: ToEngine) {
        self.engine
            .send(message)
            .expect("the sync thread is running");
    }

    /// Saves block `number` of the shared note, holding `text`, with its note and notebook, and tells the engine.
    pub fn save_block(&mut self, number: u8, text: &str) {
        let mut order_key = OrderKey::between(None, None);
        for _ in 1..number {
            order_key = OrderKey::between(Some(&order_key), None);
        }
        let block = Block::new(BlockParts {
            id: BlockId::new(id(3, number)),
            order_key,
            kind: Kind::Body,
            indent: Indent::new(0).expect("an indent"),
            text: text.to_owned(),
            spans: Vec::new(),
        })
        .expect("a block");
        let save = Save {
            notebooks: vec![NotebookToPut {
                id: NotebookId::new(id(1, 1)),
                name: "Journal".to_owned(),
                created: Time::from_unix_millis(CREATED),
            }],
            notes: vec![NoteToPut {
                id: shared_note(),
                notebook: NotebookId::new(id(1, 1)),
                created: Time::from_unix_millis(CREATED),
                modified: Time::from_unix_millis(CREATED),
                written: None,
                deleted: None,
            }],
            blocks: vec![NoteBlock {
                note: shared_note(),
                block,
            }],
            ..Save::default()
        };
        assert_eq!(
            self.ask(StorageRequest::Save(Box::new(save))),
            StorageAnswer::Saved
        );
        self.tell(ToEngine::Saved);
    }

    /// The texts of the shared note's blocks in this device's library file.
    pub fn note_texts(&mut self) -> Vec<String> {
        let request = NoteRequest {
            note: shared_note(),
            part: NotePart::Whole,
        };
        match self.try_ask(StorageRequest::ReadNote(request)) {
            Err(StoreError::UnknownNote) => Vec::new(),
            Ok(StorageAnswer::Blocks(read)) => read
                .blocks
                .iter()
                .map(|note_block| note_block.block.text().to_owned())
                .collect(),
            other => panic!("the note's blocks are read, not {other:?}"),
        }
    }

    /// Takes in what the engine sent, as the app does: keeps the newest status, writes each remote change and
    /// answers it, and answers each key store request unavailable.
    pub fn take_in(&mut self) {
        while let Some(message) = self.engine.try_receive() {
            match message {
                ToApp::Status(status) => self.status = Some(status),
                ToApp::RemoteChange {
                    change,
                    remote_change,
                } => {
                    let ids: Vec<_> = remote_change.items.iter().map(|item| item.id).collect();
                    let refused = match self
                        .ask(StorageRequest::ApplyRemoteChange(Box::new(remote_change)))
                    {
                        StorageAnswer::RemoteChangeWritten(written) => written.refused,
                        _ => ids,
                    };
                    self.tell(ToEngine::ChangeApplied { change, refused });
                }
                ToApp::AskKeyStore(_) => {
                    self.tell(ToEngine::KeyStoreAnswered(KeyStoreAnswer::Unavailable));
                }
            }
        }
    }

    /// Takes in what the engine sends until `reached` holds of the device, or fails after [`PATIENCE`] saying
    /// what it waited for.
    pub fn wait_until(&mut self, waited_for: &str, mut reached: impl FnMut(&mut Self) -> bool) {
        let until = Instant::now() + PATIENCE;
        loop {
            self.take_in();
            if reached(self) {
                return;
            }
            assert!(
                Instant::now() < until,
                "the device never reached {waited_for}; its status is {:?}",
                self.status
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for TestDevice {
    fn drop(&mut self) {
        self.tell(ToEngine::Close);
        if !std::thread::panicking() {
            let _ignored = std::fs::remove_dir_all(&self.folder);
        }
    }
}
