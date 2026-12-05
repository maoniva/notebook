//! The sync engine: joining a library, the records the server stores, named by [`record_name`], and their payloads, the plaintext of a
//! record in one canonical form ([`payload`], [`content_from_payload`]); the rounds that pull, apply and push, as a
//! state machine with no input or output of its own ([`SyncRounds`]); the part work it runs on the storage thread
//! ([`SyncPartWork`]) and the receipt of a remote change ([`SyncReceipt`]); and its file part in the library file,
//! [`SYNC_FILE_PART`], whose tables only this crate reads and writes. `docs/design/sync.md` holds the design.

mod access;
mod account;
mod joining;
mod key_items;
mod merging;
mod part_work;
mod payloads;
mod pulling;
mod pushing;
mod record_names;
mod rounds;
mod sources;
mod starter;
mod sync_tables;

pub use access::SyncAccess;
pub use account::{AccountReply, AccountRequest};
pub use joining::{DEVICE_KEY_ACCOUNT, SESSION_RENEWED_BEFORE_MILLISECONDS};
pub use key_items::{KEY_ITEM_FORM, library_key_of};
pub use part_work::{
    BESIDE_TOMBSTONE_RECORDS, MergeReading, NoteLosingBlocks, PartWorkAnswer, PlaceRead,
    PushedRecord, QueuedRecord, ReadRecord, ReceiptRecord, RecordToRead, SyncPartWork,
    SyncPartWorkJob, SyncReceipt,
};
pub use payloads::{PAYLOAD_FORMAT, PayloadProblem, content_from_payload, payload};
pub use record_names::{content_of_record_name, record_kind, record_name};
pub use rounds::{
    PUSH_PASSES, QUEUE_ROWS_READ, RoundEnding, RoundStep, SLICE_ATTEMPTS, SLICE_RECORDS,
    SYNCING_TOLD_AFTER_MILLISECONDS, SyncRounds,
};
pub use sources::EngineSources;
pub use starter::STARTER_NOTEBOOK_NAME;
pub use sync_tables::{Agreed, JoinedLibrary, SYNC_FILE_PART, StoredSession, SyncLibraryRow};
