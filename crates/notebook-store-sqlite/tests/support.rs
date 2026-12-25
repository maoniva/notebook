use std::ops::Deref;
use std::path::{Path, PathBuf};

use std::sync::mpsc::{self, Sender};

use notebook_store::{
    FilePart, PartTransaction, PartWork, PartWorkSender, RequestNumber, Storage, StorageAnswer,
    StorageRequest, StoreError,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_test_support::ScratchFolder;

/// The path of a library file in a new folder for one test, which goes when the test passes.
pub struct ScratchLibrary {
    path: PathBuf,
    _folder: ScratchFolder,
}

impl Deref for ScratchLibrary {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for ScratchLibrary {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

pub fn new_library() -> ScratchLibrary {
    let folder =
        ScratchFolder::new("tests/notebook-store-sqlite").expect("the test folder is made");
    ScratchLibrary {
        path: folder.path().join("library.sqlite"),
        _folder: folder,
    }
}

/// A storage thread, asked one request at a time.
pub struct Asker {
    storage: Storage,
    part_work: PartWorkSender,
    next_number: u64,
    _library: Option<ScratchLibrary>,
}

impl Asker {
    pub fn start() -> Self {
        Self::start_with_file_parts(Vec::new())
    }

    /// A storage thread that knows the file parts `file_parts`.
    pub fn start_with_file_parts(file_parts: Vec<FilePart>) -> Self {
        let (storage, part_work) =
            start_storage_thread_with_file_parts(file_parts).expect("the storage thread starts");
        Self::over(storage, part_work)
    }

    /// The asker of a storage thread the test started itself.
    pub const fn over(storage: Storage, part_work: PartWorkSender) -> Self {
        Self {
            storage,
            part_work,
            next_number: 1,
            _library: None,
        }
    }

    /// Sends `work` as part work and waits for what it gives, or for why it failed.
    pub fn in_part_work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut PartTransaction<'_>) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        self.send_part_work(work)
            .recv()
            .expect("the part work is finished")
    }

    /// Sends `work` as part work without waiting, and gives the channel its answer comes on.
    pub fn send_part_work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut PartTransaction<'_>) -> Result<T, StoreError> + Send + 'static,
    ) -> mpsc::Receiver<Result<T, StoreError>> {
        let (answer, answered) = mpsc::channel();
        self.part_work
            .send(Box::new(TestPartWork {
                work: Some(Box::new(work)),
                given: None,
                answer,
            }))
            .expect("the storage thread is running");
        answered
    }

    /// A storage thread with a new library open, which goes when the asker does and the test passes.
    pub fn open_new() -> Self {
        let library = new_library();
        let asker = Self::open(&library);
        Self {
            _library: Some(library),
            ..asker
        }
    }

    pub fn ask(&mut self, request: StorageRequest) -> Result<StorageAnswer, StoreError> {
        let number = self.send(request);
        self.answer_to(number)
    }

    /// Sends `request` without waiting, and gives the number its reply carries.
    pub fn send(&mut self, request: StorageRequest) -> RequestNumber {
        let number = RequestNumber(self.next_number);
        self.next_number += 1;
        self.storage
            .send(number, request)
            .expect("the storage thread is running");
        number
    }

    /// Waits for the next reply, which must be the one to the request numbered `number`.
    pub fn answer_to(&self, number: RequestNumber) -> Result<StorageAnswer, StoreError> {
        let reply = self
            .storage
            .wait_for_reply()
            .expect("the storage thread replies");
        assert_eq!(reply.request_number, number);
        reply.answer
    }

    pub fn open(path: &std::path::Path) -> Self {
        let mut asker = Self::start();
        assert_eq!(
            asker.ask(StorageRequest::Open(path.to_path_buf())),
            Ok(StorageAnswer::Opened)
        );
        asker
    }

    pub fn close(mut self) {
        assert_eq!(self.ask(StorageRequest::Close), Ok(StorageAnswer::Closed));
    }
}

use notebook_model::{
    Alt, AltState, Annotation, AnnotationData, Block, BlockId, BlockParts, DatePart, Formats,
    GenerationId, GenerationTextOffset, GivenDatePart, Id, Indent, Kind, NoteId, NotebookId,
    OrderKey, Reading, SettingValue, SettingWrites, SettingsHolder, Source, Span, StoredSettings,
    SyncedEntry, SyncedSettingRow, SyncedSettings, TextOffset, Time, WrittenDateAnnotation,
};
use notebook_store::{
    ChangeNumber, ContentId, FingerprintedTextLayoutEnvironment, NoteBlock, NoteToPut,
    NotebookToPut, Save, SyncedNotebook,
};

pub const CREATED: i64 = 1_763_500_000_000;

pub fn fixed_id(kind: u8, number: u32) -> Id {
    let [a, b, c, d] = number.to_be_bytes();
    Id::new(
        Time::from_unix_millis(CREATED),
        [kind, a, b, c, d, 0, 0, 0, 0, 0],
    )
}

pub fn notebook_id() -> NotebookId {
    NotebookId::new(fixed_id(1, 0))
}

pub fn note_id(number: u32) -> NoteId {
    NoteId::new(fixed_id(2, number))
}

pub fn block_id(number: u32) -> BlockId {
    BlockId::new(fixed_id(3, number))
}

pub const ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 17,
    layout_fingerprint: *b"fonts-01",
};

/// The blocks of one note, with order keys made one after another.
pub fn note_blocks(note: u32, texts: &[&str], first_block: u32) -> Vec<NoteBlock> {
    let mut order_key: Option<OrderKey> = None;
    texts
        .iter()
        .zip(first_block..)
        .map(|(text, number)| {
            let key = OrderKey::between(order_key.as_ref(), None);
            order_key = Some(key.clone());
            NoteBlock {
                note: note_id(note),
                block: Block::new(BlockParts {
                    id: block_id(number),
                    order_key: key,
                    kind: Kind::Body,
                    indent: Indent::new(0).expect("an indent"),
                    text: (*text).to_owned(),
                    spans: vec![],
                    sources: Vec::new(),
                    annotations: Vec::new(),
                })
                .expect("a block"),
            }
        })
        .collect()
}

/// A notebook as the reader gives it while it holds no synced value.
pub fn without_settings(notebook: NotebookToPut) -> SyncedNotebook {
    SyncedNotebook {
        notebook,
        settings: SyncedSettings::default(),
    }
}

pub fn notebook_to_put() -> NotebookToPut {
    NotebookToPut {
        id: notebook_id(),
        name: "Journal".to_owned(),
        created: Time::from_unix_millis(CREATED),
    }
}

pub fn note_to_put(note: u32) -> NoteToPut {
    NoteToPut {
        written: None,
        id: note_id(note),
        notebook: notebook_id(),
        created: Time::from_unix_millis(CREATED + i64::from(note)),
        modified: Time::from_unix_millis(CREATED + 1000 + i64::from(note)),
        deleted: None,
    }
}

/// A save of one notebook with `notes` notes of `blocks_per_note` blocks each, the blocks numbered in notebook
/// order from 0.
pub fn notebook_save(notes: u32, blocks_per_note: u32) -> Save {
    let mut save = Save {
        notebooks: vec![notebook_to_put()],
        ..Save::default()
    };
    for note in 0..notes {
        save.notes.push(note_to_put(note));
        let texts: Vec<String> = (0..blocks_per_note)
            .map(|block| format!("note {note} block {block}"))
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        save.blocks
            .extend(note_blocks(note, &texts, note * blocks_per_note));
    }
    save
}

pub fn formatted_block(note: u32, number: u32, order_key: OrderKey) -> NoteBlock {
    let text = "Hello wörld";
    let offset = |byte| TextOffset::new(text, byte).expect("an offset");
    NoteBlock {
        note: note_id(note),
        block: Block::new(BlockParts {
            id: block_id(number),
            order_key,
            kind: Kind::Checkbox { checked: true },
            indent: Indent::new(8).expect("an indent"),
            text: text.to_owned(),
            spans: vec![
                Span {
                    start: offset(0),
                    end: offset(5),
                    formats: Formats::BOLD,
                },
                Span {
                    start: offset(6),
                    end: offset(10),
                    formats: Formats::BOLD.with(Formats::ITALIC),
                },
            ],
            sources: Vec::new(),
            annotations: Vec::new(),
        })
        .expect("a block"),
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

pub fn read_settings(asker: &mut Asker) -> StoredSettings {
    match asker.ask(StorageRequest::ReadSettings) {
        Ok(StorageAnswer::Settings(stored)) => stored,
        other => panic!("reading the settings answers with them, not {other:?}"),
    }
}

pub fn save_settings(asker: &mut Asker, settings: SettingWrites) {
    let save = Save {
        settings,
        ..Save::default()
    };
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(save))),
        Ok(StorageAnswer::Saved)
    );
}

pub fn synced(
    holder: SettingsHolder,
    setting: &str,
    platform: &str,
    value: Option<i64>,
    changed: i64,
) -> SyncedSettingRow {
    SyncedSettingRow {
        holder,
        entry: SyncedEntry {
            setting: setting.to_owned(),
            platform: platform.to_owned(),
            value: value.map(SettingValue::Number),
            changed: Time::from_unix_millis(CREATED + changed),
        },
    }
}

pub fn synced_writes(rows: Vec<SyncedSettingRow>) -> SettingWrites {
    SettingWrites {
        synced: rows,
        ..SettingWrites::default()
    }
}

pub fn queued(asker: &Asker) -> Vec<(ContentId, i64)> {
    asker
        .in_part_work(|transaction| transaction.read_change_queue(ChangeNumber(0), 1000))
        .expect("the change queue is read")
        .into_iter()
        .map(|change| (change.id, change.change_number.0))
        .collect()
}

pub fn library_with_a_notebook() -> (ScratchLibrary, Asker) {
    let path = new_library();
    let mut asker = Asker::open(&path);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(0, 0)))),
        Ok(StorageAnswer::Saved)
    );
    (path, asker)
}

/// The generation the worked block of `docs/design/generated-text.md` names.
pub fn worked_generation() -> GenerationId {
    GenerationId::new(Id::from_bytes([
        0x01, 0x90, 0xa4, 0xb2, 0x6c, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x10,
    ]))
}

/// The worked block of `docs/design/generated-text.md`, block 0 of note 0: a sourced text with a written date
/// annotation and an unresolved alt.
pub fn worked_block() -> NoteBlock {
    let text = "June 17th: the quick fox";
    let text_offset = |byte| TextOffset::new(text, byte).expect("a text offset");
    let reading = |text: &str, confidence| Reading {
        text: text.to_owned(),
        confidence,
    };
    let source = Source {
        start: text_offset(0),
        end: text_offset(24),
        generation: worked_generation(),
        generation_start: GenerationTextOffset::new(0),
    };
    let date = Annotation {
        start: text_offset(0),
        end: text_offset(9),
        data: AnnotationData::WrittenDateAnnotation(WrittenDateAnnotation {
            day: DatePart::as_given(GivenDatePart::Shown(17)),
            month: DatePart::as_given(GivenDatePart::Shown(6)),
            year: DatePart::as_given(GivenDatePart::Guessed(Some(2024))),
        }),
    };
    let alt = Annotation {
        start: text_offset(15),
        end: text_offset(20),
        data: AnnotationData::Alt(Alt {
            made_by_correction: false,
            state: AltState::Unresolved,
            generation: worked_generation(),
            generation_start: GenerationTextOffset::new(15),
            generation_end: GenerationTextOffset::new(20),
            readings: vec![
                reading("quick", None),
                reading("quiet", Some(87)),
                reading("quirk", Some(10)),
            ],
        }),
    };
    changed_block(note_blocks(0, &[text], 0).remove(0), |parts| {
        parts.sources = vec![source];
        parts.annotations = vec![date, alt];
    })
}

/// `note_block` with its block built again from its parts as `change` leaves them.
pub fn changed_block(note_block: NoteBlock, change: impl FnOnce(&mut BlockParts)) -> NoteBlock {
    let mut parts = note_block.block.into_parts();
    change(&mut parts);
    NoteBlock {
        note: note_block.note,
        block: Block::new(parts).expect("a block"),
    }
}
