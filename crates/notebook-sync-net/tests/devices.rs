use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use notebook_model::{
    Block, BlockId, BlockParts, Id, Indent, Kind, NoteBlock, NoteId, NotebookId, OrderKey, Time,
};
use notebook_store::{
    NotePart, NoteRequest, NoteToPut, NotebookToPut, RequestNumber, Save, Storage, StorageAnswer,
    StorageRequest, StoreError,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync_contract::{
    KeyStore, KeyStoreAnswer, KeyStoreRequest, SecretBytes, SyncEngine, SyncStatus, ToApp, ToEngine,
};
use notebook_sync_net::{
    SYNC_FILE_PART, SyncServerAddress, SyncThreadClock, SystemClock, start_sync_thread,
};

const SCRATCH_AREA: &str = "tests/notebook-sync-net";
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

type KeyItems = BTreeMap<String, SecretBytes>;

/// The library keys every device of a test holds, as iCloud Keychain carries them between a person's devices.
#[derive(Clone, Debug, Default)]
pub struct SharedLibraryKeys(Arc<Mutex<KeyItems>>);

/// A device on the test's side: its library file in a folder of its own, its storage thread, and its sync thread,
/// whose messages it takes in as the app would, answering its key store requests from the shared library keys and
/// a device key store of its own.
pub struct TestDevice {
    folder: PathBuf,
    storage: Storage,
    engine: Option<SyncEngine>,
    library_keys: SharedLibraryKeys,
    device_keys: KeyItems,
    next_request: u64,
    /// The newest sync status the engine sent.
    pub status: Option<SyncStatus>,
    /// How many times the engine asked to read every library key.
    pub library_key_reads: u32,
}

impl TestDevice {
    /// A device with a new library file and a device key store of its own, syncing with the server at `address`
    /// with the library keys `library_keys`, and in front.
    pub fn start(address: &str, library_keys: &SharedLibraryKeys) -> Self {
        Self::start_on_clock(address, library_keys, SystemClock)
    }

    /// A device as [`Self::start`] makes, whose sync thread goes by `clock`.
    pub fn start_on_clock(
        address: &str,
        library_keys: &SharedLibraryKeys,
        clock: impl SyncThreadClock,
    ) -> Self {
        let folder = notebook_test_support::worktree_scratch_folder()
            .join(SCRATCH_AREA)
            .join(format!(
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
            part_work,
            clock,
        )
        .expect("the sync thread starts");
        let mut device = Self {
            folder,
            storage,
            engine: Some(engine),
            library_keys: library_keys.clone(),
            device_keys: KeyItems::new(),
            next_request: 1,
            status: None,
            library_key_reads: 0,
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
        assert!(self.try_tell(message), "the sync thread is running");
    }

    /// Sends the engine a message of the sync contract, and says whether its sync thread took it.
    pub fn try_tell(&self, message: ToEngine) -> bool {
        self.engine
            .as_ref()
            .is_some_and(|engine| engine.send(message).is_ok())
    }

    /// Drops the app's end of the engine, as an app that ends without `Close` does.
    pub fn drop_engine(&mut self) {
        self.engine = None;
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
            sources: Vec::new(),
            annotations: Vec::new(),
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
    /// answers it, and answers each key store request.
    pub fn take_in(&mut self) {
        while let Some(message) = self.engine.as_ref().and_then(SyncEngine::try_receive) {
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
                ToApp::AskKeyStore(request) => {
                    let answer = self.answer_key_store(request);
                    self.tell(ToEngine::KeyStoreAnswered(answer));
                }
            }
        }
    }

    fn answer_key_store(&mut self, request: KeyStoreRequest) -> KeyStoreAnswer {
        if request == KeyStoreRequest::ReadEvery(KeyStore::LibraryKeys) {
            self.library_key_reads += 1;
        }
        let store = match &request {
            KeyStoreRequest::ReadEvery(store)
            | KeyStoreRequest::Write { store, .. }
            | KeyStoreRequest::Delete { store, .. } => *store,
        };
        match store {
            KeyStore::DeviceKey => answer_from(&mut self.device_keys, request),
            KeyStore::LibraryKeys => answer_from(
                &mut self
                    .library_keys
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
                request,
            ),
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
        let _ended_already = self.try_tell(ToEngine::Close);
        if !std::thread::panicking() {
            let _ignored = std::fs::remove_dir_all(&self.folder);
        }
    }
}

fn answer_from(items: &mut KeyItems, request: KeyStoreRequest) -> KeyStoreAnswer {
    match request {
        KeyStoreRequest::ReadEvery(_) => KeyStoreAnswer::Read(
            items
                .iter()
                .map(|(account, value)| (account.clone(), value.clone()))
                .collect(),
        ),
        KeyStoreRequest::Write { account, value, .. } => {
            if let Some(held) = items.get(&account) {
                return KeyStoreAnswer::AlreadyThere(held.clone());
            }
            items.insert(account, value);
            KeyStoreAnswer::Written
        }
        KeyStoreRequest::Delete { account, .. } => {
            items.remove(&account);
            KeyStoreAnswer::Deleted
        }
    }
}
