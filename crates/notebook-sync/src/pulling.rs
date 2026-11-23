use notebook_store::{Content, ContentId};
use sync_protocol::{RecordName, ServerRecord, Version};

use crate::access::SyncAccess;
use crate::payloads::content_from_payload;
use crate::record_names::content_of_record_name;

/// A record pulled from the server and opened: its payload and what it holds, or that it was deleted there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PulledRecord {
    /// The notebook, note or block it is the record of.
    pub id: ContentId,
    /// The server's copy, or `None` when the record was deleted there.
    pub copy: Option<ServerCopy>,
}

/// The server's copy of a record, opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCopy {
    /// Its version.
    pub version: Version,
    /// Its payload.
    pub payload: Vec<u8>,
    /// What the payload holds.
    pub content: Content,
}

/// The records of a page, and those deleted, opened in order, the deletions after the records in the order of
/// [`deletion_rank`]; a record this client cannot name or read is left out.
pub fn opened_records(
    access: &SyncAccess,
    records: &[ServerRecord],
    deletions: &[RecordName],
) -> Vec<PulledRecord> {
    let mut pulled: Vec<PulledRecord> = records
        .iter()
        .filter_map(|record| opened_record(access, record))
        .collect();
    let mut deleted: Vec<PulledRecord> = deletions
        .iter()
        .filter_map(|name| {
            Some(PulledRecord {
                id: content_of_record_name(name.as_str())?,
                copy: None,
            })
        })
        .collect();
    deleted.sort_by_key(|pulled| deletion_rank(pulled.id));
    pulled.extend(deleted);
    pulled
}

/// Where a deletion goes in a page: blocks first, then notes, then notebooks, so that removing a note or a notebook
/// meets none of what it holds that the page also deletes.
const fn deletion_rank(id: ContentId) -> u8 {
    match id {
        ContentId::Block(_) => 0,
        ContentId::Note(_) => 1,
        ContentId::Notebook(_) => 2,
    }
}

fn opened_record(access: &SyncAccess, record: &ServerRecord) -> Option<PulledRecord> {
    let id = content_of_record_name(record.name.as_str())?;
    let payload = access
        .payload_key
        .open(record.payload.bytes(), record.name.as_str().as_bytes())?;
    let content = content_from_payload(id, &payload).ok()?;
    Some(PulledRecord {
        id,
        copy: Some(ServerCopy {
            version: record.version,
            payload,
            content,
        }),
    })
}
