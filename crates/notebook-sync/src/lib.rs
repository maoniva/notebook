//! The sync engine: the records the server stores, named by [`record_name`], and their payloads, the plaintext of a
//! record in one canonical form ([`payload`], [`content_from_payload`]); and its file part in the library file,
//! [`SYNC_FILE_PART`], whose tables only this crate reads and writes. `docs/design/sync.md` holds the design.

mod payloads;
mod record_names;
mod sync_tables;

pub use payloads::{PAYLOAD_FORMAT, PayloadProblem, content_from_payload, payload};
pub use record_names::{content_of_record_name, record_kind, record_name};
pub use sync_tables::SYNC_FILE_PART;
