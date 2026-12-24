use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};

use notebook_model::{SettingValue, SettingsHolder, SyncedEntry, SyncedSettingRow, Time};
use notebook_store::{
    FilePart, PartTransaction, PartWork, PartWorkSender, RequestNumber, Storage, StorageAnswer,
    StorageRequest, StoreError,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;

pub const NINETY_ONE_DAYS_AFTER_THE_HARNESS_START: u64 = 1_807_862_400_000;
const SCRATCH_FOLDER: &str = "/var/tmp/notebook-rust/tests/notebook-sync";
static NEXT_FOLDER: AtomicU32 = AtomicU32::new(0);

/// A library file in a new folder of its own, which goes when the test passes.
pub struct ScratchLibrary {
    folder: PathBuf,
}

impl ScratchLibrary {
    pub fn new() -> Self {
        let folder = Path::new(SCRATCH_FOLDER).join(format!(
            "{}-{}",
            std::process::id(),
            NEXT_FOLDER.fetch_add(1, Ordering::Relaxed)
        ));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).expect("an old folder is removed");
        }
        std::fs::create_dir_all(&folder).expect("the folder is made");
        Self { folder }
    }

    /// A library file holding the bytes of `saved`.
    pub fn holding(saved: &[u8]) -> Self {
        let library = Self::new();
        std::fs::write(library.path(), saved).expect("the saved file is copied");
        library
    }

    pub fn path(&self) -> PathBuf {
        self.folder.join("library.sqlite")
    }
}

impl Drop for ScratchLibrary {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ignored = std::fs::remove_dir_all(&self.folder);
        }
    }
}

/// A storage thread that knows some file parts, asked one request or piece of part work at a time.
pub struct Asker {
    storage: Storage,
    part_work: PartWorkSender,
    next_number: u64,
}

impl Asker {
    pub fn start(file_parts: Vec<FilePart>) -> Self {
        let (storage, part_work) =
            start_storage_thread_with_file_parts(file_parts).expect("the storage thread starts");
        Self {
            storage,
            part_work,
            next_number: 1,
        }
    }

    pub fn ask(&mut self, request: StorageRequest) -> Result<StorageAnswer, StoreError> {
        let number = RequestNumber(self.next_number);
        self.next_number += 1;
        self.storage
            .send(number, request)
            .expect("the storage thread is running");
        let reply = self
            .storage
            .wait_for_reply()
            .expect("the storage thread replies");
        assert_eq!(reply.request_number, number);
        reply.answer
    }

    pub const fn part_work(&self) -> &PartWorkSender {
        &self.part_work
    }

    pub fn open(&mut self, path: &Path) -> Result<StorageAnswer, StoreError> {
        self.ask(StorageRequest::Open(path.to_path_buf()))
    }

    pub fn close(mut self) {
        assert_eq!(self.ask(StorageRequest::Close), Ok(StorageAnswer::Closed));
    }

    /// Sends `work` as part work and waits for what it gives, or for why it failed.
    pub fn in_part_work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut PartTransaction<'_>) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let (answer, answered) = mpsc::channel();
        self.part_work
            .send(Box::new(TestPartWork {
                work: Some(Box::new(work)),
                given: None,
                answer,
            }))
            .expect("the storage thread is running");
        answered.recv().expect("the part work is finished")
    }
}

type TestWork<T> = Box<dyn FnOnce(&mut PartTransaction<'_>) -> Result<T, StoreError> + Send>;

struct TestPartWork<T> {
    work: Option<TestWork<T>>,
    given: Option<T>,
    answer: Sender<Result<T, StoreError>>,
}

impl<T: Send> PartWork for TestPartWork<T> {
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError> {
        let work = self.work.take().expect("part work runs once");
        self.given = Some(work(transaction)?);
        Ok(())
    }

    fn finish(self: Box<Self>, outcome: Result<(), StoreError>) {
        let Self { given, answer, .. } = *self;
        let answered = outcome.map(|()| given.expect("the work gave a value"));
        answer
            .send(answered)
            .expect("the test waits for the answer");
    }
}

/// The font `font` set for `holder` on every device, `changed` milliseconds after 1970.
pub fn font_of(holder: SettingsHolder, font: &str, changed: i64) -> SyncedSettingRow {
    row_of(
        holder,
        "font",
        "",
        SettingValue::Text(font.to_owned()),
        changed,
    )
}

/// The value of `setting` for `holder` under `platform`, `changed` milliseconds after 1970.
pub fn row_of(
    holder: SettingsHolder,
    setting: &str,
    platform: &str,
    value: SettingValue,
    changed: i64,
) -> SyncedSettingRow {
    SyncedSettingRow {
        holder,
        entry: SyncedEntry {
            setting: setting.to_owned(),
            platform: platform.to_owned(),
            value: Some(value),
            changed: Time::from_unix_millis(changed),
        },
    }
}
