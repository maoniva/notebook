use std::ops::Deref;
use std::path::{Path, PathBuf};

use notebook_store::{RequestNumber, Storage, StorageAnswer, StorageRequest, StoreError};
use notebook_store_sqlite::start_storage_thread;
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
    next_number: u64,
    _library: Option<ScratchLibrary>,
}

impl Asker {
    pub fn start() -> Self {
        Self {
            storage: start_storage_thread().expect("the storage thread starts"),
            next_number: 1,
            _library: None,
        }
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
    Block, BlockId, BlockParts, Formats, Id, Indent, Kind, NoteId, NotebookId, OrderKey, Span,
    TextOffset, Time,
};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, NoteBlock, NoteToPut, NotebookToPut, Save,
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
                })
                .expect("a block"),
            }
        })
        .collect()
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
        })
        .expect("a block"),
    }
}
