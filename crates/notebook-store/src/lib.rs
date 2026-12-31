//! The tables and every database query, and turning rows into blocks and back.
//!
//! `notebook-store` talks to the database only through [`Database`], and to the rest of the app only by message:
//! [`storage_link`] makes the two ends, the storage thread runs [`StorageServer::serve`], and the caller sends
//! [`StorageRequest`]s through [`Storage`] and takes [`StorageReply`]s back. `docs/design/storage.md` holds the
//! tables and the statements.

mod app_data_folder;
mod change_queue;
mod choices;
mod database;
mod deleted_notes;
mod environments;
mod error;
mod file_parts;
mod gathered_blocks;
mod ignored_words;
mod last_in_use;
mod library_file;
mod list_numbering_above;
mod part_work;
mod read;
mod read_around;
mod remote_change;
mod requests;
mod rows;
mod save;
mod search;
mod search_index_merging;
mod settings;
mod sidebars;
mod storage;
mod walk;
mod window_place;

pub use app_data_folder::{
    PROTECTED_DATA_FOLDERS_LIST, app_data_folder_prefixes, app_data_folders_holding,
};
pub use change_queue::{
    ChangeNumber, Content, ContentId, QueuedChange, StoredContent, SyncedNotebook,
};
pub use database::{Database, DatabaseError, FileAccess, Row, Value};
pub use error::StoreError;
pub use file_parts::FilePart;
pub use library_file::{LIBRARY_FILE_VERSION, library_file_tables_fingerprint};
pub use part_work::{PartTransaction, PartWork, PartWorkSender};
pub use remote_change::{
    RemoteChange, RemoteChangeReceipt, RemoteChangeWritten, RemoteItem, StoredNote,
};
pub use requests::{
    BlocksAround, BlocksRead, BlocksRequest, DeletedNote, Direction,
    FingerprintedTextLayoutEnvironment, LaunchAnchor, LaunchPlace, LaunchRequest, LaunchedNotebook,
    MeasuredEnvironment, NoteBlock, NoteHeight, NotePart, NoteRequest, NoteSummary, NoteToPut,
    NotebookSummary, NotebookToPut, PlaceRequest, Save, SavedChoices, SavedSidebar, SavedSidebars,
    SavedWindowPlace, SearchHit, SearchRequest, StorageAnswer, StorageRequest,
    ViewportAnchorToSave,
};
pub use storage::storage_on_the_calling_thread;
pub use storage::{
    ReplyWake, RequestNumber, Storage, StorageEnded, StorageLink, StorageReply, StorageServer,
    storage_link, storage_link_with_file_parts,
};
