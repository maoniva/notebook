//! The sync engine: the records the server stores, named by [`record_name`], and their payloads, the plaintext of a
//! record in one canonical form ([`payload`], [`content_from_payload`]); the rounds that pull, apply and push, as a
//! state machine with no input or output of its own ([`SyncRounds`]); the part work it runs on the storage thread
//! ([`SyncPartWork`]) and the receipt of a remote change ([`SyncReceipt`]); and its file part in the library file,
//! [`SYNC_FILE_PART`], whose tables only this crate reads and writes. `docs/design/sync.md` holds the design.

mod access;
mod merging;
mod part_work;
mod payloads;
mod pulling;
mod pushing;
mod record_names;
mod rounds;
mod sync_tables;

pub use access::SyncAccess;
pub use part_work::{
    MergeReading, PartWorkAnswer, PlaceRead, PushedRecord, QueuedRecord, ReadRecord, ReceiptRecord,
    RecordToRead, SyncPartWork, SyncPartWorkJob, SyncReceipt,
};
pub use payloads::{PAYLOAD_FORMAT, PayloadProblem, content_from_payload, payload};
pub use record_names::{content_of_record_name, record_kind, record_name};
pub use rounds::{
    PUSH_PASSES, QUEUE_ROWS_READ, RoundStep, SLICE_ATTEMPTS, SLICE_RECORDS, SyncRounds,
};
pub use sync_tables::{Agreed, SYNC_FILE_PART};
