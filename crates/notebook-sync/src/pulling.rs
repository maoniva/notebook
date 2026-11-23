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

/// The records of a page, and those deleted, opened in order; a record this client cannot name or read is left out.
pub fn opened_records(
    access: &SyncAccess,
    records: &[ServerRecord],
    deletions: &[RecordName],
) -> Vec<PulledRecord> {
    let mut pulled: Vec<PulledRecord> = records
        .iter()
        .filter_map(|record| opened_record(access, record))
        .collect();
    pulled.extend(deletions.iter().filter_map(|name| {
        Some(PulledRecord {
            id: content_of_record_name(name.as_str())?,
            copy: None,
        })
    }));
    pulled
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
